#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Architecture boundary lints for R1 (error types), R2 (platform cfg), R3 (env seam)."""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2] / "crates"

R1_BASELINE_EXEMPT = {
    ("tessera-app/src/cli/layout_cli.rs", 24),
}

R2_RECORDED_EXCEPTIONS = {
    "tessera-backend/src/lib.rs",  # documented in crates/tessera-backend/AGENTS.md
    "tessera-app/src/cli.rs",      # CLI platform module wiring
}

R3_TOOLKIT_OWN_ENV = {
    "tessera-ui-gtk-toolkit": ("GTK_",),
    "tessera-ui-qt": ("QT_",),
    "tessera-ui-platform-freedesktop": ("DBUS_",),
}


def strip_cfg_test(lines: list[str]) -> list[tuple[int, str]]:
    """Return (1-based line_no, text) pairs outside #[cfg(test)] blocks."""
    out: list[tuple[int, str]] = []
    in_cfg_test = False
    pending_cfg_test = False
    depth = 0
    for i, ln in enumerate(lines, 1):
        s = ln.strip()
        if re.match(r"#\[cfg\((test|all\(test\b)", s):
            pending_cfg_test = True
            continue
        if pending_cfg_test:
            if s.startswith("#["):
                continue
            if "{" in ln:
                in_cfg_test = True
                depth = ln.count("{") - ln.count("}")
                pending_cfg_test = False
                if depth <= 0:
                    in_cfg_test = False
                continue
            if s.endswith(";"):
                pending_cfg_test = False
                continue
        if in_cfg_test:
            depth += ln.count("{") - ln.count("}")
            if depth <= 0:
                in_cfg_test = False
            continue
        out.append((i, ln))
    return out


def is_exempt_path(rel: str, name: str) -> bool:
    return (
        name == "build.rs"
        or "/build/" in rel
        or "/tests/" in rel
        or rel.endswith(("tests.rs", "test_support.rs", "test_env.rs"))
        or "/examples/" in rel
    )


def main() -> int:
    fails: list[str] = []
    for p in sorted(ROOT.rglob("*.rs")):
        if p.is_relative_to(ROOT / "crates/tessera-pro"):
            continue
        if "/target/" in str(p):
            continue
        rel = str(p.relative_to(ROOT))
        if is_exempt_path(rel, p.name):
            continue
        lines = p.read_text(errors="replace").splitlines()
        prod_lines = strip_cfg_test(lines)

        # R1: no Result<_, String> in production crate src
        for i, ln in prod_lines:
            if (rel, i) in R1_BASELINE_EXEMPT:
                continue
            if re.search(r"Result\s*<[^>]*,\s*String\s*>", ln):
                fails.append(f"R1-no-string-error {rel}:{i}: {ln.strip()[:100]}")

        # R2: platform cfg allowlist (adapters + recorded exceptions)
        prod_txt = "\n".join(ln for _, ln in prod_lines)
        if re.search(
            r"cfg\s*\(\s*target_(os|env|abi|vendor|family)|cfg!\s*\(\s*target_|cfg_attr.*target_(os|env)",
            prod_txt,
        ):
            if (
                not rel.startswith(("tessera-app/src/platform", "tessera-backend-", "tessera-ui-"))
                and rel not in R2_RECORDED_EXCEPTIONS
            ):
                fails.append(f"R2-platform-cfg {rel}:1: platform cfg outside allowlist")

        # R3: runtime env reads only via tessera-app/src/platform* or toolkit-own env
        crate = rel.split("/", 1)[0]
        toolkit_prefixes = R3_TOOLKIT_OWN_ENV.get(crate, ())
        for i, ln in prod_lines:
            m = re.search(r'std::env::(var|var_os|vars|vars_os)\s*\(\s*"([^"]+)"', ln)
            if not m:
                continue
            var_name = m.group(2)
            if var_name.startswith("CARGO_") or "allow(clippy::disallowed_methods)" in ln:
                continue
            if rel.startswith("tessera-app/src/platform"):
                continue
            if toolkit_prefixes and var_name.startswith(toolkit_prefixes):
                continue
            fails.append(f"R3-env-seam {rel}:{i}: {ln.strip()[:100]}")

    print(f"checked R1/R2/R3: {len(fails)} violations")
    for f in fails:
        print(f)
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
