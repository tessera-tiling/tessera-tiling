# Changelog

## 1.0.0-beta.1 (2026-12-22)

### ✨ Features

* initial open-core release of Tessera ([ff98b21](https://github.com/tessera-tiling/tessera-tiling/commit/ff98b21f8d15077f2569f16b887ccfd00ad17143))

### 🐛 Bug Fixes

* **release:** give the official-tree relicense UTF-8 IO and python3 in the containers ([19045a2](https://github.com/tessera-tiling/tessera-tiling/commit/19045a2933c230eca4972f2ab4ee26c49e44c3aa))
* **release:** set the AUR recipe's pkgver from the release version ([d2d867d](https://github.com/tessera-tiling/tessera-tiling/commit/d2d867dd547ea1be387bf2289f63267860893a1f))

## [1.0.0-alpha.7](https://github.com/tessera-tiling/tessera-tiling/compare/1.0.0-alpha.6...1.0.0-alpha.7) (2026-12-22)

### 🐛 Bug Fixes

* **capture:** read mapped GTK sheets and opaque window pixels ([f5ad712](https://github.com/tessera-tiling/tessera-tiling/commit/f5ad71280d5121e663258e4be8839491c3495245))
* **capture:** supply the window picker in the Qt rule editor fixture ([181a473](https://github.com/tessera-tiling/tessera-tiling/commit/181a473b0fc3e031b7694ed844034d92e2b702e5))
* **cross-platform-heading:** WinUI is_dark() + Adwaita heading text ink ([f414549](https://github.com/tessera-tiling/tessera-tiling/commit/f41454974e796116c0f540a340b57f301e9acf41))
* **gtk:** drop the duplicate preview language clone ([67d3d2b](https://github.com/tessera-tiling/tessera-tiling/commit/67d3d2b5b4e69ad877f727bf835a1ee720ed5158))
* **gtk:** judge preview palette on flat paint of layout picture ([9f7d049](https://github.com/tessera-tiling/tessera-tiling/commit/9f7d049d27dc0497ed1dc8cc39aa54072412b4b9))
* **gtk:** report icon state only when known ([114294f](https://github.com/tessera-tiling/tessera-tiling/commit/114294fa2af395e98279c4f4378914bbabf1041c))
* **macos-capture:** write narrow dumps in parity-gate dump mode ([dc23264](https://github.com/tessera-tiling/tessera-tiling/commit/dc23264d48fe1fe7e674f62a48fa79014f1519ee))
* **macos-capture:** write narrow dumps in parity-gate dump mode ([7248902](https://github.com/tessera-tiling/tessera-tiling/commit/7248902e5c18293e3e6b7b20faa19a96b1feee0b))
* **macos-preview:** report the box radius and leave system bezels unmeasured ([7d8036a](https://github.com/tessera-tiling/tessera-tiling/commit/7d8036a323cc098ee162356e33821c7d332a1ef1))
* **macos:** dump accent fill for parity ([da9790b](https://github.com/tessera-tiling/tessera-tiling/commit/da9790bd332ae3fb790f04085647f82146bb1c06))
* **macos:** ignore unbordered bezel fill ([02508fe](https://github.com/tessera-tiling/tessera-tiling/commit/02508fe12da6bfe6866971f54eed25e695e768ff))
* **macos:** report painted bezel fill in parity dump ([b34f1eb](https://github.com/tessera-tiling/tessera-tiling/commit/b34f1eb5644909ac5852acf27e8e868ef66c78cf))
* **previews:** match localized Rules test windows ([30c6748](https://github.com/tessera-tiling/tessera-tiling/commit/30c67486719187d064a0cee293e46683317ff262))
* **previews:** render the Rules parity fixtures in English under TESSERA_LANG=en ([6c4fda0](https://github.com/tessera-tiling/tessera-tiling/commit/6c4fda00d78386748b381022b2ae6a8573d0d2d9))
* **previews:** show no shortcut conflict at rest on Windows and macOS ([bf0fee6](https://github.com/tessera-tiling/tessera-tiling/commit/bf0fee6e7ea6186996cee0bee7523d17f6c10946))
* **preview:** translate sample window names via TESSERA_LANG ([9d826c9](https://github.com/tessera-tiling/tessera-tiling/commit/9d826c9fe68dbaf16a64480e420a3f73da5e58b6))
* **qt:** conditional row floor mirrors core row_size ([63fb011](https://github.com/tessera-tiling/tessera-tiling/commit/63fb011e8365b5f4e2cd430e40a337e39666b0b0))
* **qt:** draw a rule above every sidebar group caption ([eeb4a94](https://github.com/tessera-tiling/tessera-tiling/commit/eeb4a9444d3f8346b7f7398fe0104e8b0ee2769a))
* **qt:** draw Rules section headings at body text size ([a57e5fb](https://github.com/tessera-tiling/tessera-tiling/commit/a57e5fb87f4433c1827ec1b0547603c5f4948513))
* **qt:** report foreground and fill in the parity tree dump ([526ad52](https://github.com/tessera-tiling/tessera-tiling/commit/526ad525311568466d2ced5bd1f414e2c4ca40d6))
* **qt:** report HUD presence from the preview probe ([e8d5cbe](https://github.com/tessera-tiling/tessera-tiling/commit/e8d5cbe83af11c81eef7e47addc61059241d9eaa))
* **qt:** report icon resolution in parity dump ([a866737](https://github.com/tessera-tiling/tessera-tiling/commit/a86673782f32bd9eac4b6fcdb3651b300b4b23fa))
* **qt:** report observed icon state ([0c01e25](https://github.com/tessera-tiling/tessera-tiling/commit/0c01e25b496f9c1b64e6a98e152fbc11bc75c368))
* **tessera-app:** resolve CLI test binary from Nextest runtime path ([fa9dbd7](https://github.com/tessera-tiling/tessera-tiling/commit/fa9dbd7fb4650d0e84ca5f2a10a018205b1397f4))
* **tessera-ui-qt:** accept the shared shortcut-conflict preview state ([85ae8b0](https://github.com/tessera-tiling/tessera-tiling/commit/85ae8b007149db8e9eded0841744ae489da69441))
* **toolkit:** solve sidebar separator lead from core values ([b2abe70](https://github.com/tessera-tiling/tessera-tiling/commit/b2abe70d173eafb91938b293951c6501e888d2e1))
* **ui-adwaita:** build the preview dump helpers only where they are used ([7ee2373](https://github.com/tessera-tiling/tessera-tiling/commit/7ee2373a3b08a7d357f9b4457477d51a919f37d1))
* **ui-gtk:** drop unused DARK_CLASS after XFCE token cleanup ([332129d](https://github.com/tessera-tiling/tessera-tiling/commit/332129dbec16dc24792b217e44807886f1221fe9))
* **ui-gtk:** give the preferences window its height back when the work area grows ([f76c319](https://github.com/tessera-tiling/tessera-tiling/commit/f76c3196cb18a1a0da38da88b95eb4dc99656dae))
* **ui-gtk:** hold the asked window width and its form before layout ([7d34e84](https://github.com/tessera-tiling/tessera-tiling/commit/7d34e84f42beb63813f1dac7560fd52ef3842f97))
* **ui-gtk:** keep the sidebar row under the line as tall as the others ([2933a1f](https://github.com/tessera-tiling/tessera-tiling/commit/2933a1f220f33a0a607df91e833cc7c731bdb5c6))
* **ui-gtk:** render nav badge as filled pill from core values ([8cd0f7f](https://github.com/tessera-tiling/tessera-tiling/commit/8cd0f7f5df2c1aa0a69a566feca66bbf3326c584))
* **ui-gtk:** report whether a dumped icon loaded ([d0e2612](https://github.com/tessera-tiling/tessera-tiling/commit/d0e2612c04d9c2882b1528715d21bb5914ede109))
* **ui-gtk:** resolve XFCE colors from GTK theme tokens ([1dc0297](https://github.com/tessera-tiling/tessera-tiling/commit/1dc0297a812bc8779754abb25558de0c636be893))
* **ui-iced:** size and colour the sidebar nav badge from the core ([1473d4b](https://github.com/tessera-tiling/tessera-tiling/commit/1473d4ba545adc35fda1623a6a13ba8f5f17d465))
* **ui-macos:** draw the sidebar conflict badge as a filled warn pill ([ca75869](https://github.com/tessera-tiling/tessera-tiling/commit/ca75869d338ca8f83f7fedf94a075dcdb2614e78))
* **ui-macos:** remove duplicate nav-badge definitions ([31c70dd](https://github.com/tessera-tiling/tessera-tiling/commit/31c70dd67e7cd7d7a36ac7411aeb7594572eedef))
* **ui-macos:** run the sidebar separator across its row ([1ab2473](https://github.com/tessera-tiling/tessera-tiling/commit/1ab247378809a3806755e934d3a09f8b56a80ebc))
* **ui-preview:** set the areas window state flags in the provider previews ([4408b1c](https://github.com/tessera-tiling/tessera-tiling/commit/4408b1cd04f1b75fc58c86e5a9de24322e73b237))
* **ui-qt:** draw valid custom-script status as core tag pill ([bcaad15](https://github.com/tessera-tiling/tessera-tiling/commit/bcaad157043176a0465bebb5c212d26c92ca3201))
* **ui-qt:** paint grouped card face on the picture-less Application page ([a8d8d64](https://github.com/tessera-tiling/tessera-tiling/commit/a8d8d645399e06154fbfc50f9b0b96e89439d241))
* **ui-qt:** render nav badge as filled pill from core values ([d9dd67e](https://github.com/tessera-tiling/tessera-tiling/commit/d9dd67e8878f680474974c09a0ed5a673c1bf063))
* **ui-qt:** report corner radius in the parity tree dump ([ba532fa](https://github.com/tessera-tiling/tessera-tiling/commit/ba532fac22467ad475191a5809373014d2d4e10f))
* **ui-windows:** draw the sidebar line above About ([f4aa897](https://github.com/tessera-tiling/tessera-tiling/commit/f4aa897008e13a220a4da8bf32e8fe15dc1cb82e))
* **ui-windows:** keep one line above About in a full pane ([8c2909c](https://github.com/tessera-tiling/tessera-tiling/commit/8c2909c598cbdbc014465a60c9cfe2b1cb14f9b8))
* **ui-windows:** offer click picker in every preview state for new-rule dialog gate ([858182b](https://github.com/tessera-tiling/tessera-tiling/commit/858182be985e1765fb7f376a9688d310d74b035f))
* **ui-windows:** paint headings in the text role ([952fb39](https://github.com/tessera-tiling/tessera-tiling/commit/952fb39df1a5c63693db064f8a43dc154af64f11))
* **ui-windows:** render nav badge as filled pill from core values ([cab167e](https://github.com/tessera-tiling/tessera-tiling/commit/cab167e74a86197af8adb993a8ef7540c2528696))
* **ui-windows:** set tree hyperlink automation name to spoken text ([9529fd2](https://github.com/tessera-tiling/tessera-tiling/commit/9529fd2e22f3b87eba0aba193a48eb318ddffaae))
* **ui:** declare the sidebar conflict badge as the prototype's filled warn pill ([8a090eb](https://github.com/tessera-tiling/tessera-tiling/commit/8a090eb70d6c910be1736c0edd14d3ac67fe1092))
* **ui:** drop duplicate NavBadgeValues definition breaking the build ([25541e6](https://github.com/tessera-tiling/tessera-tiling/commit/25541e6bc79266c538b3f0bf4ae5c72102d34ace))
* **ui:** word the Rules verdict chain button Edit like the prototype ([bfdc250](https://github.com/tessera-tiling/tessera-tiling/commit/bfdc2508d8925ca0eb577ab067301e72ba82d2f4))

### 📝 Documentation

* **macos:** state why the appearance restore is safe ([75dac7d](https://github.com/tessera-tiling/tessera-tiling/commit/75dac7df24332f40c39d4a129e84b54da62204c7))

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
