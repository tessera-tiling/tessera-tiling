// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * The socket the daemon connects to: accepting a peer, proving which process it is, reading and writing frames and
 * the limits that keep one same-user peer from starving the Shell. What a frame means is the caller's business:
 * `onCommand` receives each decoded request and nothing in here looks inside one.
 *
 * - Local Unix domain socket bound to the user runtime directory ($XDG_RUNTIME_DIR/tessera-gnome.sock).
 * - Peer authentication: the connecting peer's UID must equal the process UID (any process of the same user passes it, same-user
 *   trust), and a controller must also run one of the admitted Tessera executables (`peerIsTessera`).
 * - Bounded output: frames go out asynchronously through a per-connection queue capped at MAX_QUEUED_BYTES; a peer that stops
 *   reading is dropped, the Shell main loop never waits on it.
 * - Bounded peers: see the deadlines, MAX_CONNECTIONS and the request budgets below.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import { POLICY } from './policy.js';

Gio._promisify(Gio.InputStream.prototype, 'read_bytes_async', 'read_bytes_finish');
Gio._promisify(Gio.OutputStream.prototype, 'write_bytes_async', 'write_bytes_finish');

// The executables admitted as the controller (target of the peer's `/proc/<pid>/exe`): these and
// the absolute paths the install step wrote to PEERS_FILE next to metadata.json (read once, at start()).
const DEFAULT_PEER_EXECUTABLES = POLICY.system_peer_executables;
const PEERS_FILE = 'peers.json';
const DELETED_SUFFIX = ' (deleted)';
const SOCKET_NAME = POLICY.socket_name;
const SOCKET_REFUSED_FOREIGN_OWNER = 'socket-refused-foreign-owner';
const SOCKET_REFUSED_NOT_A_SOCKET = 'socket-refused-not-a-socket';
const MAX_FRAME_BYTES = POLICY.limits.max_frame_bytes;
const MAX_QUEUED_BYTES = POLICY.limits.max_queued_bytes; // unsent bytes a peer may leave queued before it is dropped
const MAX_CONNECTIONS = POLICY.limits.max_connections; // concurrent peers: beyond this the Shell refuses a new connection instead of growing without bound
const HANDSHAKE_DEADLINE_S = POLICY.limits.handshake_deadline_s; // seconds from accept to a completed handshake
const IDLE_DEADLINE_S = POLICY.limits.idle_deadline_s; // seconds a handshaken peer may stay silent; the protocol has no keepalive, so a daemon that only listens is dropped too: the Rust client notices the closed socket (reader EOF wakes the loop, `drain_events` disconnects) and the connector redials under a new epoch with a fresh snapshot
const RATE_BURST = POLICY.limits.rate_burst; // requests a peer may send back to back
const RATE_PER_SECOND = POLICY.limits.rate_per_second; // sustained requests per second before the peer is dropped
const BYTES_BURST = POLICY.limits.bytes_burst; // request bytes a peer may send back to back; at least one maximal frame
const BYTES_PER_SECOND = POLICY.limits.bytes_per_second; // sustained request bytes per second (each frame is parsed synchronously in the Shell main loop)

// The twin of `tessera_backend::limits::admit_peer`: the position of the tracked peer to drop for
// a newcomer, -1 when none has to go, null when the newcomer is refused. `handshaken` lists the
// tracked peers oldest first.
export function admitPeer(handshaken, cap) {
    if (handshaken.length < cap) return -1;
    const pending = handshaken.indexOf(false);
    return pending < 0 ? null : pending;
}

// Pure bucket step (twin of `tessera_backend::admit`): refill by `elapsed` seconds, then charge one request and `bytes`.
// Returns the new buckets, or null when over budget (the peer is then dropped).
export function admit(tokens, byteTokens, elapsed, bytes) {
    const refilled = Math.min(RATE_BURST, tokens + elapsed * RATE_PER_SECOND);
    const refilledBytes = Math.min(BYTES_BURST, byteTokens + elapsed * BYTES_PER_SECOND);
    if (refilled < 1 || refilledBytes < bytes) return null;
    return { tokens: refilled - 1, byteTokens: refilledBytes - bytes };
}

export class Transport {
    // `directory`: Gio.File of the installed extension directory (null when the Shell gave none).
    // `onCommand(connection, command)` receives every decoded request; `onDrop(connection)` hears every connection that
    // ends; `isHandshaken(connection)` tells which deadline a peer is on.
    constructor(directory, { onCommand, onDrop, isHandshaken }) {
        this._directory = directory;
        this._onCommand = onCommand;
        this._onDrop = onDrop;
        this._isHandshaken = isHandshaken;
        this._service = null;
        this._connections = new Map(); // connection -> { cancellable, queue, queued, writing, closing }, from accept to drop
        this._allowedExecutables = new Set(); // filled by start(): nothing is admitted before
    }

    start() {
        this._allowedExecutables = this._peerExecutables();
        this._setupSocket();
    }

    // Ends every connection, then closes the socket and removes its path.
    stop() {
        for (const connection of [...this._connections.keys()]) this.drop(connection);

        if (this._service) {
            // stop() only stops accepting: the listening socket stays open until close(), which must come after it.
            this._service.stop();
            this._service.close();
            this._service = null;
        }

        // A refused path is not ours: the helper leaves it alone.
        const socketPath = this._getSocketPath();
        this._removeStaleSocket(socketPath);
        this._removeStaleSocket(`${socketPath}.tmp`);
    }

    // Whether the process that connected runs one of the admitted executables. Fail-closed: an unreadable or deleted
    // `exe`, or no pid, is not Tessera.
    peerIsTessera(connection) {
        const pid = this._connections.get(connection)?.pid ?? 0;
        if (!Number.isInteger(pid) || pid <= 0) return false;
        let exe;
        try {
            exe = GLib.file_read_link(`/proc/${pid}/exe`);
        } catch (e) {
            return false;
        }
        if (typeof exe !== 'string' || exe.endsWith(DELETED_SUFFIX)) return false;
        return this._allowedExecutables.has(exe);
    }

    // Queues a frame for the peer. The Shell main loop must never wait on a peer, so output is
    // asynchronous and bounded: a peer that stops reading is dropped once MAX_QUEUED_BYTES wait unsent.
    send(connection, responseObj) {
        const link = this._connections.get(connection);
        if (!link) return;
        const bytes = new TextEncoder().encode(JSON.stringify(responseObj));
        // One buffer per frame: a Gio.DataOutputStream wrapper would close the socket's base stream when collected.
        const frame = new Uint8Array(4 + bytes.length);
        new DataView(frame.buffer).setUint32(0, bytes.length, false);
        frame.set(bytes, 4);
        if (link.queued + frame.length > MAX_QUEUED_BYTES) {
            this.drop(connection);
            return;
        }
        link.queue.push(frame);
        link.queued += frame.length;
        if (!link.writing) this._flush(connection, link);
    }

    // Closes once everything queued is written, so a refusal reaches the peer first.
    closeAfterFlush(connection) {
        const link = this._connections.get(connection);
        if (!link) return;
        link.closing = true;
        if (!link.writing) this.drop(connection);
    }

    // The one way a connection ends: reads and writes still waiting are cancelled, then the socket is closed.
    drop(connection) {
        const link = this._connections.get(connection);
        if (!link) return;
        this._connections.delete(connection);
        this._onDrop(connection);
        link.cancellable.cancel();
        if (link.timer) GLib.source_remove(link.timer);
        link.timer = 0;
        try {
            connection.close(null);
        } catch (e) {
            // Already closed
        }
    }

    _getSocketPath() {
        const runtimeDir = GLib.get_user_runtime_dir();
        return GLib.build_filenamev([runtimeDir, SOCKET_NAME]);
    }

    // Deletes a leftover socket only when it is a socket owned by this user; returns null when the
    // path is free to bind, or a typed refusal code (the foreign file is never touched).
    _removeStaleSocket(path) {
        const file = Gio.File.new_for_path(path);
        let info;
        try {
            info = file.query_info('unix::uid,unix::mode', Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
        } catch (e) {
            return null; // absent: nothing to delete
        }
        if (info.get_attribute_uint32('unix::uid') !== Gio.Credentials.new().get_unix_user()) {
            return SOCKET_REFUSED_FOREIGN_OWNER;
        }
        if ((info.get_attribute_uint32('unix::mode') & 0o170000) !== 0o140000) {
            return SOCKET_REFUSED_NOT_A_SOCKET;
        }
        try {
            file.delete(null);
        } catch (e) {}
        return null;
    }

    _setupSocket() {
        const socketPath = this._getSocketPath();
        // Bound under a temporary name and renamed once private: socketPath never exists with the
        // umask's mode, which the daemon's connector refuses for good.
        const tmpPath = `${socketPath}.tmp`;
        const refusal = this._removeStaleSocket(socketPath) ?? this._removeStaleSocket(tmpPath);
        if (refusal) {
            log(`Tessera GNOME socket refused: ${refusal} (${socketPath})`);
            return;
        }

        const address = Gio.UnixSocketAddress.new_with_type(
            tmpPath,
            Gio.UnixSocketAddressType.PATH
        );

        this._service = new Gio.SocketService();
        try {
            this._service.add_address(address, Gio.SocketType.STREAM, Gio.SocketProtocol.DEFAULT, null);
            // Private to the user whatever the umask; the runtime dir is already 0700.
            GLib.chmod(tmpPath, 0o600);
            if (GLib.rename(tmpPath, socketPath) !== 0) throw new Error(`cannot move ${tmpPath} to ${socketPath}`);
            this._service.connect('incoming', (service, connection) => {
                this._handleIncoming(connection);
                return true;
            });
            this._service.start();
        } catch (e) {
            logError(e, 'Failed to start Tessera GNOME socket service');
        }
    }

    _handleIncoming(connection) {
        // Peer must be the same uid as this process; missing credentials are denied. Its pid is
        // kept for the executable check of the handshake (0 when the kernel gave none).
        let pid = 0;
        try {
            const credentials = connection.get_socket().get_credentials();
            if (!credentials || credentials.get_unix_user() !== Gio.Credentials.new().get_unix_user()) {
                connection.close(null);
                return;
            }
            try {
                pid = credentials.get_unix_pid();
            } catch (e) {
                pid = 0;
            }
        } catch (e) {
            connection.close(null);
            return;
        }

        // Bounded peers: the Shell tracks every accepted connection. At the cap the oldest peer
        // that has not handshaken makes room (the one handshaken peer is the controller and is
        // never evicted for a newcomer). Otherwise the newcomer is refused.
        const peers = Array.from(this._connections.keys());
        const evicted = admitPeer(peers.map(peer => this._isHandshaken(peer)), MAX_CONNECTIONS);
        if (evicted === null) {
            connection.close(null);
            return;
        }
        if (evicted >= 0) this.drop(peers[evicted]);

        const now = this._nowSeconds();
        const link = {
            cancellable: new Gio.Cancellable(), queue: [], queued: 0, writing: false, closing: false,
            acceptedAt: now, activeAt: now, tokens: RATE_BURST, tokensAt: now, byteTokens: BYTES_BURST, timer: 0, pid,
        };
        this._connections.set(connection, link);
        this._armDeadline(connection, link);
        this._readFrames(connection, link).catch(() => {}).finally(() => this.drop(connection));
    }

    // The executables admitted as the controller, computed once per start().
    _peerExecutables() {
        return new Set([...DEFAULT_PEER_EXECUTABLES, ...this._installedPeers()]);
    }

    // The absolute paths in PEERS_FILE; a missing or unreadable file adds none, so the peer check only narrows.
    _installedPeers() {
        if (!this._directory) return [];
        try {
            const [, bytes] = this._directory.get_child(PEERS_FILE).load_contents(null);
            const listed = JSON.parse(new TextDecoder().decode(bytes));
            return Array.isArray(listed) ? listed.filter(p => typeof p === 'string' && p.startsWith('/')) : [];
        } catch (e) {
            console.warn(`Tessera: ${PEERS_FILE} not read: ${e}`);
            return [];
        }
    }

    _nowSeconds() {
        return GLib.get_monotonic_time() / 1e6;
    }

    // The drop time of a peer: HANDSHAKE_DEADLINE_S after accept until it handshakes, then
    // IDLE_DEADLINE_S after its last request.
    _deadlineAt(connection, link) {
        return this._isHandshaken(connection)
            ? link.activeAt + IDLE_DEADLINE_S
            : link.acceptedAt + HANDSHAKE_DEADLINE_S;
    }

    // Per-peer millisecond deadline timer; re-arm if the callback arrives early.
    _armDeadline(connection, link) {
        const waitMs = Math.max(
            1,
            Math.ceil((this._deadlineAt(connection, link) - this._nowSeconds()) * 1000)
        );
        link.timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, waitMs, () => {
            link.timer = 0;
            if (!this._connections.has(connection)) return GLib.SOURCE_REMOVE;
            if (this._nowSeconds() >= this._deadlineAt(connection, link)) this.drop(connection);
            else this._armDeadline(connection, link);
            return GLib.SOURCE_REMOVE;
        });
    }

    // Token buckets per peer: every request costs one token and its frame length in byte tokens.
    _admitRequest(link, bytes) {
        const now = this._nowSeconds();
        const verdict = admit(link.tokens, link.byteTokens, now - link.tokensAt, bytes);
        link.tokensAt = now;
        link.activeAt = now;
        if (!verdict) return false;
        link.tokens = verdict.tokens;
        link.byteTokens = verdict.byteTokens;
        return true;
    }

    // Reads exactly `length` bytes; throws on EOF.
    async _readExact(input, length, cancellable) {
        const out = new Uint8Array(length);
        let offset = 0;
        while (offset < length) {
            const bytes = await input.read_bytes_async(length - offset, GLib.PRIORITY_DEFAULT, cancellable);
            const chunk = bytes.get_data();
            if (!chunk || chunk.length === 0) {
                throw new Error('EOF');
            }
            out.set(chunk, offset);
            offset += chunk.length;
        }
        return out;
    }

    async _readFrames(connection, link) {
        const cancellable = link.cancellable;
        const input = connection.get_input_stream();
        while (!cancellable.is_cancelled()) {
            const header = await this._readExact(input, 4, cancellable);
            const length = new DataView(header.buffer, header.byteOffset, header.byteLength).getUint32(0, false); // big-endian, as send()
            if (length > MAX_FRAME_BYTES) {
                return;
            }
            const payload = await this._readExact(input, length, cancellable);
            if (cancellable.is_cancelled()) return; // dropped while the payload was being read
            if (!this._admitRequest(link, 4 + length)) return; // flooding: the connection is dropped
            this._onCommand(connection, JSON.parse(new TextDecoder().decode(payload)));
        }
    }

    // Writes the queue one frame at a time (a stream runs one operation at a time). A frame stays
    // queued until it is out, so `queued` counts every unsent byte.
    async _flush(connection, link) {
        link.writing = true;
        try {
            const stream = connection.get_output_stream();
            while (link.queue.length) {
                const frame = link.queue[0];
                for (let sent = 0; sent < frame.length;) {
                    // Not write_all_async: GJS frees the buffer it marshals when that call returns, while the write may
                    // still be pending. write_bytes_async keeps its own copy, and may take only part of the frame.
                    const written = await stream.write_bytes_async(frame.subarray(sent), GLib.PRIORITY_DEFAULT, link.cancellable);
                    if (written <= 0) throw new Error('write made no progress');
                    sent += written;
                }
                link.queue.shift();
                link.queued -= frame.length;
            }
        } catch (e) {
            this.drop(connection); // the peer is gone, or the connection was dropped under the write
            return;
        } finally {
            link.writing = false;
        }
        if (link.closing) this.drop(connection);
    }
}
