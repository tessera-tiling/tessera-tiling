# Tessera Homebrew tap (template)

This folder is the review copy of the cask and README for the tap
`tessera-tiling/homebrew-tessera-tiling`. The release workflow fills the version and the
checksum of the release `.dmg` into `tessera.rb` and stores it as a build artifact.
Nothing is published from here.

## Read this before the command

The Tessera app is not signed with an Apple Developer ID and is not notarized.
macOS blocks it the first time you open it, and Homebrew core does not accept it.
The tap is your own: Homebrew treats a tap of a third party as unsupported.

1. Open the app once. macOS refuses. Then open Apple menu > System Settings >
   Privacy & Security, scroll to Security and click **Open Anyway**. The button
   shows for about an hour after the attempt; enter your password when asked.
   Apple: https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac
2. Allow Accessibility: Apple menu > System Settings > Privacy & Security >
   Accessibility, switch Tessera on (use the add button at the bottom of the list if
   it is not listed) and click Open.
   Apple: https://support.apple.com/guide/mac-help/allow-accessibility-apps-to-access-your-mac-mh43185/mac
3. After **each update** the old permission stops working, even if System Settings
   still shows Tessera as allowed. Remove Tessera from the Accessibility list (or run
   `tccutil reset Accessibility app.tesseratiling.Tessera`) and grant it again.

## Install

```sh
brew install --cask tessera-tiling/tessera-tiling/tessera
```

## Uninstall

```sh
brew uninstall --cask tessera
```

If a release is signed and notarized, prefer a signed `.dmg` once it exists.
