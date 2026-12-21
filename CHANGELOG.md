# Changelog

## [1.0.0-alpha.6](https://github.com/tessera-tiling/tessera-tiling/compare/1.0.0-alpha.5...1.0.0-alpha.6) (2026-12-21)

### 🐛 Bug Fixes

* **gtk,winui:** keep card-title heading at card-title size on alpha ([549b0c4](https://github.com/tessera-tiling/tessera-tiling/commit/549b0c4a51b1195e6501089ef41415c958bb08bd))
* **gtk:** mark rules order hint key row as inline run ([a318320](https://github.com/tessera-tiling/tessera-tiling/commit/a31832045f9fe52742b392a90011ea20d9425b38))
* **gtk:** restore navigation host compilation ([88466c8](https://github.com/tessera-tiling/tessera-tiling/commit/88466c88ee1f266982fd5a74e780b217be0486c4))
* **i18n:** align About copy with prototype English ([df1a564](https://github.com/tessera-tiling/tessera-tiling/commit/df1a564da996e0604d89260089b44ff4b2e7a02d))
* **macos:** assert toast dismisses when core lifetime ends ([40d1b48](https://github.com/tessera-tiling/tessera-tiling/commit/40d1b488222dd1f3fa5564a1eee79c22a632bad3))
* **qt:** draw a described row at the core height ([0118f22](https://github.com/tessera-tiling/tessera-tiling/commit/0118f22c1ae9ad4f94054d76b2ac5fdc4e547a1d))
* **tessera-ui-qt:** forward key releases to shortcut capture ([30f1a1d](https://github.com/tessera-tiling/tessera-tiling/commit/30f1a1db9ee330effa4e855f91df2d56a0fed983))
* **ui-adwaita:** report icon load state in the parity dump ([ee98963](https://github.com/tessera-tiling/tessera-tiling/commit/ee98963ff660a9408c78b3808ca828d9abe43ccb))
* **ui-adwaita:** report paint only for widgets that drew ([c42baf8](https://github.com/tessera-tiling/tessera-tiling/commit/c42baf879aca470b55c1a88e0a3785df19341df4))
* **ui-adwaita:** report painted colour in the parity dump ([e7abd67](https://github.com/tessera-tiling/tessera-tiling/commit/e7abd67cfa5e403ec9ffce100189f76ed65dd740))
* **ui-gtk:** give a form row the row block pad ([e665eb0](https://github.com/tessera-tiling/tessera-tiling/commit/e665eb0ffb567b0a3dfaacd183109f5f0db4aebc))
* **ui-gtk:** paint the checked switch in the user accent ([e6bd98f](https://github.com/tessera-tiling/tessera-tiling/commit/e6bd98fb9ccbf1a9753c123781062f612e9693bb))
* **ui-macos:** state the AppKit preview's own macOS session ([e1a32b2](https://github.com/tessera-tiling/tessera-tiling/commit/e1a32b2d8669a55bdfba8fe8c9a76afa676a0056))
* **ui-qt:** offer the About clipboard copy with a real Wayland serial ([42f9ae5](https://github.com/tessera-tiling/tessera-tiling/commit/42f9ae5834f14a8028cfc054616c3021b23cbab7))
* **ui-qt:** report foreground and fill in probe tree dump ([f5f9ccb](https://github.com/tessera-tiling/tessera-tiling/commit/f5f9ccb818d4451ba3cfa590acadf2e168b52836))
* **ui-qt:** report rendered font size in probe tree dump ([fe9f8cf](https://github.com/tessera-tiling/tessera-tiling/commit/fe9f8cfd53ae8141b387bc73dedca355568a0064))
* **ui:** space the sidebar separator like the prototype ([1d9f53a](https://github.com/tessera-tiling/tessera-tiling/commit/1d9f53aff04d2ac2c3dcf60902e545500f56728f))
* **winui:** name the sidebar group caption for assistive technology ([c064b32](https://github.com/tessera-tiling/tessera-tiling/commit/c064b327c167f90aea05bf650537f128e00f7dcc))

## [1.0.0-alpha.5](https://github.com/tessera-tiling/tessera-tiling/compare/1.0.0-alpha.4...1.0.0-alpha.5) (2026-12-21)

### ✨ Features

* **backend-gnome:** announce window state on change ([7cc7049](https://github.com/tessera-tiling/tessera-tiling/commit/7cc7049db7276ea34e94c4854369088a99dca0e8))
* **ui:** name the height of a described preference row ([4584efa](https://github.com/tessera-tiling/tessera-tiling/commit/4584efa6fff0973e80a016fe5f2e7f93a259994a))

### 🐛 Bug Fixes

* **ui-linux-test-support:** read the GTK question focus without the window manager ([7da7b49](https://github.com/tessera-tiling/tessera-tiling/commit/7da7b497ed73098ba0a7c5d023bf257c4767c207))
* **ui-macos:** emit icon load state in the parity dump ([7800203](https://github.com/tessera-tiling/tessera-tiling/commit/7800203fdcb1279d827a5e2fe60b05838d05008d))
* **windows-list:** report listed fullscreen windows as fullscreen, never floating ([9904e50](https://github.com/tessera-tiling/tessera-tiling/commit/9904e50c2e1e4495406dd50d5783b235e5b42696))
* **x11-tests:** drop stray fullscreen field from RawWindow helper ([45a336b](https://github.com/tessera-tiling/tessera-tiling/commit/45a336bec506f2acb63682dffa79f669a5338b0e))

### 📝 Documentation

* **rpm:** the worker flag, not the bcond default, selects the branch ([9f6e354](https://github.com/tessera-tiling/tessera-tiling/commit/9f6e3545fbd2ea88be49556bff5f16ef5d71f2fc))

## [1.0.0-alpha.4](https://github.com/tessera-tiling/tessera-tiling/compare/1.0.0-alpha.3...1.0.0-alpha.4) (2026-12-21)

### 🐛 Bug Fixes

* **app:** make failed-save test hermetic to uid 0 ([1038e46](https://github.com/tessera-tiling/tessera-tiling/commit/1038e46083d28ed632bc869277a017c3c05e12d9))
* **backend-gnome:** converge live-harness extension reload on Shell state ([e0c54c1](https://github.com/tessera-tiling/tessera-tiling/commit/e0c54c1f57b36d9b870ce09be1e5c4a57e767f62))
* **backend-kwin:** converge live-harness script reload on KWin state ([796ce62](https://github.com/tessera-tiling/tessera-tiling/commit/796ce626bc207b455317bea00b94f17a6733a078))
* **backend-kwin:** drop dead initial assignment in live-harness converge loop ([579c392](https://github.com/tessera-tiling/tessera-tiling/commit/579c3924f938438ff7db21b73a6032eacf4b1640))
* **backend-macos:** list every observed window in the snapshot inventory ([0bae870](https://github.com/tessera-tiling/tessera-tiling/commit/0bae87099957120e3777950ba1f1870e18c0ade2))
* **backend-test-support:** exempt listed modal from inventory eligibility ([553b2fa](https://github.com/tessera-tiling/tessera-tiling/commit/553b2fa5bff6c62c26db49ed6380e4ab4670b2c5))
* **backend-x11:** list every observed window in inventory ([21131c6](https://github.com/tessera-tiling/tessera-tiling/commit/21131c6bfb8d779a0221fe783dc72f7c591cef2f))
* **conformance-kit:** fail inventory that drops modal shown unmanaged ([95782dd](https://github.com/tessera-tiling/tessera-tiling/commit/95782dd4d07fb643431c1d298aa99086a5456498))
* **debian:** lower tessera-ui-qt floors to trixie snapshot ([5185a6b](https://github.com/tessera-tiling/tessera-tiling/commit/5185a6b66e966b6e1046c1ed8c2f608f3e09f40e))
* **packaging:** pass rpmbuild worker bcond as separate words ([e3f6f53](https://github.com/tessera-tiling/tessera-tiling/commit/e3f6f5367a2b83ce456767ccdceecf0bc9f0a68c))
* **rpm:** gate worker file list behind worker bcond ([bbc9726](https://github.com/tessera-tiling/tessera-tiling/commit/bbc9726633b262f8740f86d7cd0fc42b9641cd1d))
* **ui-contract:** pin sidebar order after saved toast ([0a034ab](https://github.com/tessera-tiling/tessera-tiling/commit/0a034abf253ed9e5e1057fbb2db8ca4e2868e4d4))

## [1.0.0-alpha.3](https://github.com/tessera-tiling/tessera-tiling/compare/1.0.0-alpha.2...1.0.0-alpha.3) (2026-12-21)

### 🐛 Bug Fixes

* **app-test-support:** drop the duplicate replay_dirs the alpha merge left behind ([e5d7ee5](https://github.com/tessera-tiling/tessera-tiling/commit/e5d7ee5ccc960d7c6c36cdefc1ae4476a595d834))
* **app-test-support:** resolve ui plugin profile from replayed target on lookup miss ([0501958](https://github.com/tessera-tiling/tessera-tiling/commit/05019588b7f3327867b746248478b00d43200a3f))
* **app-test-support:** resolve ui plugin profile from replayed target on lookup miss ([c8a46e1](https://github.com/tessera-tiling/tessera-tiling/commit/c8a46e155d7d7dd9b9488e48a55eb980417662df))
* **app-test-support:** stage replayed ui plugin from the staged workspace copy ([d2a7a54](https://github.com/tessera-tiling/tessera-tiling/commit/d2a7a54fe7c05ca8c24891df99955e4e32edcca5))
* **qt:** integrate shortcut recorder release events ([e34346f](https://github.com/tessera-tiling/tessera-tiling/commit/e34346f8f5e58f3f9ee7e23064d61a3b202efe79))
* **tessera-app:** resolve CLI test binary from Nextest runtime path ([f24bf4e](https://github.com/tessera-tiling/tessera-tiling/commit/f24bf4e9254a4ced87f43f2dd793fcb8a4d59c23))
* **tessera-app:** resolve test binary from Nextest runtime path in startup and parity helpers ([afffcde](https://github.com/tessera-tiling/tessera-tiling/commit/afffcdee12046bc85a74641d8d16fb81a85a98c9))
* **tessera-ui-qt:** forward key releases to shortcut capture ([44121e6](https://github.com/tessera-tiling/tessera-tiling/commit/44121e67c4f03b2ebb2cdf7afe00453fc274c11a))
* **ui-gtk:** render nav badge as filled pill from core values ([6db0b76](https://github.com/tessera-tiling/tessera-tiling/commit/6db0b7683f88dcc05878d93a0b3108bf5dbe26cf))
* **ui-iced:** size and colour the sidebar nav badge from the core ([3380c48](https://github.com/tessera-tiling/tessera-tiling/commit/3380c48aa98c5661b54aedc31ad37d09d6c1180e))
* **ui-macos:** draw the sidebar conflict badge as a filled warn pill ([368468a](https://github.com/tessera-tiling/tessera-tiling/commit/368468a40f8625f21adc5d0c22c54d5107771e60))
* **ui-macos:** gate Look import on macos for Linux clippy gate ([8959aa5](https://github.com/tessera-tiling/tessera-tiling/commit/8959aa5821e0de241125e9698f7379d984355639))
* **ui-macos:** round the pill surface to what the box can show ([c9a984f](https://github.com/tessera-tiling/tessera-tiling/commit/c9a984f6d39f6b13bfd1fc681ef577221a9cd702))
* **ui-qt:** render nav badge as filled pill from core values ([6d16cd3](https://github.com/tessera-tiling/tessera-tiling/commit/6d16cd3fddbe6c65a36bd7f090975e5966999e1a))
* **ui-windows:** render nav badge as filled pill from core values ([d456930](https://github.com/tessera-tiling/tessera-tiling/commit/d4569305f90b6679439f60bbc95693d4b6fb0fb0))
* **ui:** declare the sidebar conflict badge as the prototype's filled warn pill ([c6741ec](https://github.com/tessera-tiling/tessera-tiling/commit/c6741ec8ae64b8b24191089732ed946f266d9c0c))
* **vm-test-runner:** make other-crate fixture helpers compile on Linux ([cd55705](https://github.com/tessera-tiling/tessera-tiling/commit/cd55705ad5995428474a8061bbdcf6dbbac3e74e))
* **vm-test-runner:** read replay fixtures from runtime manifest dir in other crates ([6a2e846](https://github.com/tessera-tiling/tessera-tiling/commit/6a2e84611e55686a6f6d42d43697bde175c71e49))

## [1.0.0-alpha.2](https://github.com/tessera-tiling/tessera-tiling/compare/1.0.0-alpha.1...1.0.0-alpha.2) (2026-12-20)

### 🐛 Bug Fixes

* **app:** report the observed MCP listener state on every platform ([24460d0](https://github.com/tessera-tiling/tessera-tiling/commit/24460d0ab6a94a33ce0eff11fbbf62bc3645e24f))
* **ci:** check Rust formatting per package on Windows ([344ee8b](https://github.com/tessera-tiling/tessera-tiling/commit/344ee8bdedcd3a07c205c8864d81b8fa488c61f0))
* **gtk:** give health cards the core's glyph gap and banner padding ([d0c65ad](https://github.com/tessera-tiling/tessera-tiling/commit/d0c65ad47f140028aa6e70fc0f4476ac303725d8))
* **gtk:** lay out grid columns by the core's track rule ([907c604](https://github.com/tessera-tiling/tessera-tiling/commit/907c604e5797259ab94fd2fc8298e3fb2bd199df))
* **i18n:** describe the layout HUD control as the prototype does ([ad16730](https://github.com/tessera-tiling/tessera-tiling/commit/ad16730fa36f7a9b0dc84ea0aac905dcabd4f2ee))
* **i18n:** label the diagnostics Shortcuts action as the prototype does ([6cd7001](https://github.com/tessera-tiling/tessera-tiling/commit/6cd7001a89189fa54da3eac754291e3fc4e08810))
* **i18n:** match the Layouts page description to the prototype ([8ba018b](https://github.com/tessera-tiling/tessera-tiling/commit/8ba018b1064fe525e3fc3d7ddf3336fc07a79a11))
* **i18n:** match the Mouse page description to the prototype ([bfb0228](https://github.com/tessera-tiling/tessera-tiling/commit/bfb0228d3b18689cb520a74f90e5e1b1af8b78f8))
* **i18n:** match the Rules and Shortcuts subtitles to the prototype ([344045f](https://github.com/tessera-tiling/tessera-tiling/commit/344045fae0c80d656a251b0ef0c7b415d7bffdb9))
* **i18n:** match the shared-monitor layout hint to the prototype ([97ed00f](https://github.com/tessera-tiling/tessera-tiling/commit/97ed00f4824882f29e8e5f4425fb519d5f710e4b))
* **i18n:** match the uniform window margin hint to the prototype ([5831e47](https://github.com/tessera-tiling/tessera-tiling/commit/5831e471d7bdb03affd5923c1320024e7d95ee06))
* **i18n:** point the small-window rule at both minimum sizes ([bacfa82](https://github.com/tessera-tiling/tessera-tiling/commit/bacfa8217b2cdc39b8ff886b0746b5f58ea320ef))
* **i18n:** word the Rules exceptions preview as the prototype does ([a578341](https://github.com/tessera-tiling/tessera-tiling/commit/a5783416c67e5ded977b077053618c97587dc4bd))
* **macos:** hide the HUD panel when its surface is dropped ([18ee603](https://github.com/tessera-tiling/tessera-tiling/commit/18ee6036779cc72f25f486ba62d8e51313e15f46))
* **qt:** draw the JS Studio row in the Custom layouts card ([281326d](https://github.com/tessera-tiling/tessera-tiling/commit/281326d425bfcbb8d1074ad5ad13766eb818342c))
* **test:** opt live-session regressions out of hermetic runs ([a770afc](https://github.com/tessera-tiling/tessera-tiling/commit/a770afcc06978086d25efb4346790091b4fec4ab))
* **ui-adwaita:** measure the last line of a wrapped label in the Adwaita probe inventory ([00a9054](https://github.com/tessera-tiling/tessera-tiling/commit/00a9054be4143bb343b845bfcf70eb7e3a0c0112))
* **ui-adwaita:** measure the shortcut row title in the probe inventory ([606bbbb](https://github.com/tessera-tiling/tessera-tiling/commit/606bbbb79768cdf81e695833f1b66a430975e721))
* **ui-gtk-toolkit:** describe the layouts limit boxes by their unit on GTK and libadwaita ([f7266e5](https://github.com/tessera-tiling/tessera-tiling/commit/f7266e5bb0f1705cc9d53029c5e1856f82f4c123))
* **ui-gtk-toolkit:** read the inline run from the resolved child hint ([f37b488](https://github.com/tessera-tiling/tessera-tiling/commit/f37b48895ac368598ff8ba5be4ffbb20ecd6156d))
* **ui-linux-test-support:** raise the window before a page is read ([f4174d7](https://github.com/tessera-tiling/tessera-tiling/commit/f4174d7b64498a94b698580d8eb0d74d0b416e88))
* **ui-qt:** create shortcut keycaps only once the row holds the core's keycap values ([989066b](https://github.com/tessera-tiling/tessera-tiling/commit/989066ba490fbd7f072e94e386a0f582cfc4bb3e))
* **ui-windows:** wait for the banner button's accent fill before reading it ([f5befad](https://github.com/tessera-tiling/tessera-tiling/commit/f5befad57dea2274445854912037e1a3df59f911))
* **ui:** declare the reorder hint keycap an inline run of its sentence ([aded94a](https://github.com/tessera-tiling/tessera-tiling/commit/aded94a61a10f3ae741ecbd762952347d0330dcd))
* **ui:** keep the box width of a row's number box in a column ([77c8d59](https://github.com/tessera-tiling/tessera-tiling/commit/77c8d593895bce367273cadc276818f3448fbfaa))
* **ui:** name the desktop in the GTK and Adwaita preview panels row ([2c1edd7](https://github.com/tessera-tiling/tessera-tiling/commit/2c1edd7bd52d1c48b9bfb24d545dfad33cca7ec3))
* **ui:** name the focused monitor with its connector in the Layouts badge ([8a3c2b9](https://github.com/tessera-tiling/tessera-tiling/commit/8a3c2b9b60ae0ac3d6317fc9b803e93760fd928f))
* **windows:** name tray flyout items by their label alone ([acde9c9](https://github.com/tessera-tiling/tessera-tiling/commit/acde9c99abf3412062f10dede4164e9e5b5f7050))

### ♻️ Refactoring

* **ui-test-support:** move the list and row invariants into their own module ([7b29ca5](https://github.com/tessera-tiling/tessera-tiling/commit/7b29ca5127914b9ec27b6896f3983d0b2d1df6f4))

### 📝 Documentation

* **ui-test-support:** list the layout invariant modules in the conformance charter ([47cc28a](https://github.com/tessera-tiling/tessera-tiling/commit/47cc28af60e79ae04fd8d6fceb124bf2dcd5435b))

## 1.0.0-alpha.1 (2026-12-19)

### ✨ Features

* initial open-core release of Tessera ([ff98b21](https://github.com/tessera-tiling/tessera-tiling/commit/ff98b21f8d15077f2569f16b887ccfd00ad17143))

### 🐛 Bug Fixes

* **release:** give the official-tree relicense UTF-8 IO and python3 in the containers ([19045a2](https://github.com/tessera-tiling/tessera-tiling/commit/19045a2933c230eca4972f2ab4ee26c49e44c3aa))
* **release:** set the AUR recipe's pkgver from the release version ([d2d867d](https://github.com/tessera-tiling/tessera-tiling/commit/d2d867dd547ea1be387bf2289f63267860893a1f))
