# Template of the cask for the `tessera-tiling/homebrew-tessera-tiling` tap; it is not signed.
# The release workflow replaces @VERSION@ and @DMG_SHA256@; nothing here is a real
# release. Publishing the filled file to the tap is a manual step.
cask "tessera" do
  version "@VERSION@"
  sha256 "@DMG_SHA256@"

  url "https://github.com/tessera-tiling/tessera-tiling/releases/download/#{version}/tessera-#{version}-macos-universal.dmg"
  name "Tessera"
  desc "Tiling application that arranges windows through the system's window manager"
  homepage "https://tesseratiling.app"

  depends_on macos: :golden_gate

  app "Tessera.app"

  zap trash: "~/Library/Application Support/Tessera"

  caveats do
    unsigned_accessibility
    <<~EOS
      This build has no Apple Developer ID signature and is not notarized, so macOS
      blocks it the first time you open it. Apple documents how to allow it:
        System Settings > Privacy & Security > Open Anyway
      Step by step: https://tesseratiling.app
    EOS
  end
end
