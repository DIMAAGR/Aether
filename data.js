window.AETHER_DATA = {
  "snapshot": "2026-12-28",
  "revision": "4052126b670cbd266cd877b36cb646b15215db0b",
  "apps": [
    {
      "id": "fixture-hello",
      "name": "Hello Probe",
      "category": "Fixtures",
      "framework": "Android",
      "status": "Partial",
      "kind": "Controlled fixture",
      "version": "Fixture build",
      "package": "See signed fixture lock",
      "abi": [
        "arm64-v8a"
      ],
      "reason": "Basic text presentation",
      "date": "2026-12-16",
      "reports": 1,
      "images": [
        "hello-first.png",
        "hello-close.png"
      ],
      "receipts": 1,
      "origin": "Aether",
      "icon": "assets/aether-mark.png",
      "iconSource": "Aether project mark (controlled fixture identifier)"
    },
    {
      "id": "fixture-counter",
      "name": "Counter Probe",
      "category": "Fixtures",
      "framework": "Android",
      "status": "Partial",
      "kind": "Controlled fixture",
      "version": "Fixture build",
      "package": "See signed fixture lock",
      "abi": [
        "arm64-v8a"
      ],
      "reason": "Three pointer clicks changed the counter from 0 to 3.",
      "date": "2026-12-16",
      "reports": 1,
      "images": [
        "counter-first.png",
        "counter-close.png"
      ],
      "receipts": 95,
      "origin": "Aether",
      "icon": "assets/aether-mark.png",
      "iconSource": "Aether project mark (controlled fixture identifier)"
    },
    {
      "id": "fixture-input",
      "name": "Input Probe",
      "category": "Fixtures",
      "framework": "Android",
      "status": "Partial",
      "kind": "Controlled fixture",
      "version": "Fixture build",
      "package": "See signed fixture lock",
      "abi": [
        "arm64-v8a"
      ],
      "reason": "Text copied into the second field; host input observed.",
      "date": "2026-12-16",
      "reports": 1,
      "images": [
        "input-panel.png",
        "input-close.png"
      ],
      "receipts": 30,
      "origin": "Aether",
      "icon": "assets/aether-mark.png",
      "iconSource": "Aether project mark (controlled fixture identifier)"
    },
    {
      "id": "fixture-layout",
      "name": "Layout Probe",
      "category": "Fixtures",
      "framework": "Android",
      "status": "Partial",
      "kind": "Controlled fixture",
      "version": "Fixture build",
      "package": "See signed fixture lock",
      "abi": [
        "arm64-v8a"
      ],
      "reason": "Resized through square, landscape and portrait windows. Scrolled to row 24.",
      "date": "2026-12-16",
      "reports": 1,
      "images": [
        "layout-first.png",
        "layout-close.png"
      ],
      "receipts": 65,
      "origin": "Aether",
      "icon": "assets/aether-mark.png",
      "iconSource": "Aether project mark (controlled fixture identifier)"
    },
    {
      "id": "org.fossify.math",
      "package": "org.fossify.math",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Fossify Calculator",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "1.4.0",
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed",
      "reason": "Passed the full battery on QuickCore, build 116.",
      "date": "2026-12-22",
      "reports": 0,
      "images": [
        "apps/calculator-result.png",
        "apps/calculator-history.png"
      ],
      "captions": [
        "7 + 8",
        "Saved history"
      ],
      "icon": "https://f-droid.org/repo/org.fossify.math/en-US/icon_Ck-pz2KmdAej-o4SvEzXLHWxs8jVqBaNJz4-4N4FXxE%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.math/",
      "iconSha256": "0a4fa9cf62a67407a3fa8e12bc4cd72c75b1b3c8d5a8168d273e3ee0de055f11",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-ada98088ae952eee15b21ee55bb978d1"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-ada98088ae952eee15b21ee55bb978d1"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Keypad, history and unit converter draw correctly.",
          "evidence": "activity-ada98088ae952eee15b21ee55bb978d1"
        },
        "Keyboard": {
          "result": "Not applicable",
          "note": "The app has no text field and only its own keys enter numbers. Typing on the Mac keyboard changes nothing (activity-3353cb4b)."
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Keys, menus, dialogs and a long press work: 7 + 8 gives 15.",
          "evidence": "activity-ada98088ae952eee15b21ee55bb978d1"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Not applicable",
          "note": "The app does not open or save user files."
        },
        "Persistence": {
          "result": "Observed",
          "note": "The history is still there after reopening.",
          "evidence": "activity-ada98088ae952eee15b21ee55bb978d1"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a smaller window.",
          "evidence": "activity-ada98088ae952eee15b21ee55bb978d1"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Leaves for the converter, returns with 7 + 8 kept, and closes cleanly.",
          "evidence": "activity-ada98088ae952eee15b21ee55bb978d1"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "net.youapps.calcyou",
      "package": "net.youapps.calcyou",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "CalcYou",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "5.3",
      "minSdk": [
        "23"
      ],
      "targetSdk": [
        "35"
      ],
      "sha256": "ca9e0a308c01d71af65380dbb18a7a760e86a5cb07f559c4326c541be5cf4af6",
      "reason": "Passed the full battery on QuickCore, build 116.",
      "date": "2026-12-22",
      "reports": 0,
      "images": [
        "apps/calcyou-result.png",
        "apps/calcyou-symbols.png"
      ],
      "captions": [
        "7 + 8 × 3",
        "Symbol keyboard"
      ],
      "icon": "https://f-droid.org/repo/net.youapps.calcyou/en-US/icon_rrBjgVm4tlar3kzxxN5WCHQykPUsTtmbYBf4SqEM0VM%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/net.youapps.calcyou/",
      "iconSha256": "aeb0638159b8b656abde4cf1c4de5608743290f52c4ed99b6017f84aa10cd153",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-5ea77004ab6a8fd0b4e00bb6a291a5ca"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-5ea77004ab6a8fd0b4e00bb6a291a5ca"
        },
        "Rendering": {
          "result": "Observed",
          "note": "The unit converter draws correctly.",
          "evidence": "activity-da96a20b72b53eaffae9a62b5452ddd6"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types 12.5, then copies, deletes and pastes it.",
          "evidence": "activity-60f858156ad92d4e67f91643d3839007"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Keys, scrolling and the side menu work: 7 + 8 gives 15.",
          "evidence": "activity-5ea77004ab6a8fd0b4e00bb6a291a5ca"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Not applicable",
          "note": "The app does not open or save user files."
        },
        "Persistence": {
          "result": "Not applicable",
          "note": "The app keeps no calculation or setting between sessions."
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window.",
          "evidence": "activity-60f858156ad92d4e67f91643d3839007"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Keeps the number after losing focus and closes cleanly.",
          "evidence": "activity-60f858156ad92d4e67f91643d3839007"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "com.sadellie.unitto",
      "package": "com.sadellie.unitto",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Unitto",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "Titanium yellow",
      "minSdk": [
        "23"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "84867d992141704758dd24f6a89e1b9642aa4655c82ada5613ed562426fa936c",
      "reason": "Passed the full battery on QuickCore, build 116.",
      "date": "2026-12-22",
      "reports": 0,
      "images": [
        "apps/unitto-result.png",
        "apps/unitto-converter.png"
      ],
      "captions": [
        "Calculator",
        "Fahrenheit to Celsius"
      ],
      "icon": "https://f-droid.org/repo/com.sadellie.unitto/en-US/icon_WLNMzzRfYIAWGdkvW6CYs79VKZ4YJggg6a2V0aCV27I%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/com.sadellie.unitto/",
      "iconSha256": "58b34ccf345f60801619d92f5ba098b3bf55299e18260820e9ad95d1a095dbb2",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-530b78391f09a09476891267bcc2c6e1"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-530b78391f09a09476891267bcc2c6e1"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Calculator, settings and dark theme draw correctly.",
          "evidence": "activity-3573bac7e84c61a89f7811f15e9f9770"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types 12.5, then copies, deletes and pastes it.",
          "evidence": "activity-530b78391f09a09476891267bcc2c6e1"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Units are picked and swapped with the pointer: 100 °C gives 212 °F.",
          "evidence": "activity-e6d6ff8c468e61ed783acc923a918114"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Failed",
          "note": "Currency conversion shows an error. Network access is denied to apps until M11.",
          "evidence": "activity-5e660be45017eaeda4721bb70a2169a9"
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Backup saves the settings and the database to a file on the Mac.",
          "evidence": "activity-1c9da6c77fded6a1cac0e6fdd3554ba2"
        },
        "Persistence": {
          "result": "Observed",
          "note": "History and dark theme are still there after reopening.",
          "evidence": "activity-56f321dcbe0c621a1a5cd38377cf23cc"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window.",
          "evidence": "activity-530b78391f09a09476891267bcc2c6e1"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Keeps the input when moving between screens and closes cleanly.",
          "evidence": "activity-ab1f19466772c5de3c20478c5bf59557"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "com.darkempire78.opencalculator",
      "name": "OpenCalculator",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "3.2.0",
      "package": "com.darkempire78.opencalculator",
      "abi": [],
      "minSdk": [
        "21"
      ],
      "targetSdk": [
        "34"
      ],
      "sha256": "2642613868a8a80f0ce963a4863bc153e7281b97b3bbdf36ca92a99dded7134a",
      "origin": "F-Droid",
      "reason": "Passed the full battery on QuickCore, build 116.",
      "date": "2026-12-22",
      "reports": 0,
      "icon": "https://f-droid.org/repo/com.darkempire78.opencalculator/en-US/icon_dbIkMwJcZPVKJE9anaEnXM4UfhracHYNVoP3aqMP54Q%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/com.darkempire78.opencalculator/",
      "iconSha256": "75b22433025c64f54a244f5a9da1275cce147e1ada70760d5683f76aa30fe784",
      "images": [
        "apps/opencalculator-result.png",
        "apps/opencalculator-language.png"
      ],
      "captions": [
        "Calculator",
        "Settings in Spanish"
      ],
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-249995a2c3d5d54ece0038acb99940f8"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-249995a2c3d5d54ece0038acb99940f8"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Settings and dark theme draw correctly.",
          "evidence": "activity-2cfcadb1596aac5fc811f23971b1cfc5"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types 12*3, then copies, deletes and pastes the result.",
          "evidence": "activity-249995a2c3d5d54ece0038acb99940f8"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Keys, menus and the history gesture work.",
          "evidence": "activity-633ea3c9877c6f6bd926b129a58021b5"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Not applicable",
          "note": "The app does not open or save user files."
        },
        "Persistence": {
          "result": "Observed",
          "note": "The history is still there after reopening.",
          "evidence": "activity-47688658a76fc18de7bafbd84d98d798"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window.",
          "evidence": "activity-2cfcadb1596aac5fc811f23971b1cfc5"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Survives losing focus and closes cleanly.",
          "evidence": "activity-2cfcadb1596aac5fc811f23971b1cfc5"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.fossify.calendar",
      "name": "Fossify Calendar",
      "category": "Productivity",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "1.12.2",
      "package": "org.fossify.calendar",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "2825816d0a972bd85eb289e556221293fadecfd3179a4a2531bde6f89c6f0238",
      "origin": "F-Droid",
      "reason": "Passed the full battery. Limit: printing does nothing yet and is planned for M16.",
      "date": "2026-12-23",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.calendar/en-US/icon_BAhUc7CcTB0Q-Lko-Vlp3ywXIZoeMf7r2gkDB8fIyRM%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.calendar/",
      "iconSha256": "04085473b09c4c1d10f8b928f95969df2c17219a1e31feebda090307c7c8c913",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-698cb9b9d28f9465f3dfeb875858df28"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-698cb9b9d28f9465f3dfeb875858df28"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Month view, settings and dark theme draw correctly.",
          "evidence": "activity-12251cce61a81796f0229ac6b73b6e0b"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types an event title with accents.",
          "evidence": "activity-cff4aeae05bfb05f44b2c43f93dfee53"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Creates, edits and deletes events and changes month by dragging.",
          "evidence": "activity-48ac6002fb2d30e64ccc032771e8b850"
        },
        "Audio": {
          "result": "Not verified",
          "note": "Reminder sounds were not tested. Audio output is planned for M08."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Exports events to an .ics file and imports it into a new installation.",
          "evidence": "activity-9a670c30b561cfe8f2f397cdbef68059"
        },
        "Persistence": {
          "result": "Observed",
          "note": "A saved event and the dark theme are still there after reopening.",
          "evidence": "activity-017f367cc40877ccc6ab8d5bbf3c85e8"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window.",
          "evidence": "activity-48696779c3b81f02665e422bc36b4fd9"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Returns from settings after losing focus and closes cleanly.",
          "evidence": "activity-ea73b948cd1154cc09bbc1e08951de0c"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.fossify.notes",
      "name": "Fossify Notes",
      "category": "Productivity",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "1.7.0",
      "package": "org.fossify.notes",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "5a56e0e39cc488e1f3b947d3801006d3b7450ec73c67f03195c64c5fd3b6bced",
      "origin": "F-Droid",
      "reason": "Passed the full battery. Limit: printing is planned for M16.",
      "date": "2026-12-23",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.notes/en-US/icon_kEEs7KNI8HGTavwTVK1l2bC02mkgB5LAdWTi54Z6Psc%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.notes/",
      "iconSha256": "90412ceca348f071936afc1354ad65d9b0b4da69200792c07564e2e7867a3ec7",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-e4ca620babbf0328df1c7953a05b7969"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-e4ca620babbf0328df1c7953a05b7969"
        },
        "Rendering": {
          "result": "Observed",
          "note": "The note screen and the dark theme draw correctly.",
          "evidence": "activity-7a56a43bb59a2a63213c4b5b634d1086"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types text before and after losing focus.",
          "evidence": "activity-e4ca620babbf0328df1c7953a05b7969"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Menus, dialogs, checklist items and text selection work.",
          "evidence": "activity-ef4344d38c6f20408faa2f5cdd187aa7"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Imports a text file with accents. Exporting a note also works (activity-a55879f3).",
          "evidence": "activity-92c96f303e9d5df421942d514f1d1f18"
        },
        "Persistence": {
          "result": "Observed",
          "note": "A checklist and its checked item are still there after reopening.",
          "evidence": "activity-0f1175866d4450ab692deb2991657ef8"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to shorter windows.",
          "evidence": "activity-69bf34599bd034c023ee008094d719c2"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Returns from settings with the text kept and closes cleanly.",
          "evidence": "activity-69bf34599bd034c023ee008094d719c2"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.fossify.clock",
      "name": "Fossify Clock",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "1.6.0",
      "package": "org.fossify.clock",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "43cf9f0ec45f1f1ff2df47286622e5b8f3acedaeb07b7f7641b5243dbedca079",
      "origin": "F-Droid",
      "reason": "Passed the full battery. Limit: alarms and timers are silent until audio arrives in M08.",
      "date": "2026-12-23",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.clock/en-US/icon_I2dYnnRKTH1elfKmd3Ukz-xmCT0kbq2RCMU-ttaQvrg%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.clock/",
      "iconSha256": "2367589e744a4c7d5e95f2a6777524cfec66093d246ead9108c53eb6d690beb8",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-caa4f4ecf52f8cfabea8a122d7ba4cfa"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-caa4f4ecf52f8cfabea8a122d7ba4cfa"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Timers and dialogs draw correctly.",
          "evidence": "activity-b1e43c00527f607d57866f142e964e86"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types a timer label with an accent.",
          "evidence": "activity-caa4f4ecf52f8cfabea8a122d7ba4cfa"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Sets an alarm on the dial and runs a timer to zero.",
          "evidence": "activity-106b53d4350e15c83ed0e044c5a32fa2"
        },
        "Audio": {
          "result": "Failed",
          "note": "An alarm goes off without sound. Audio output is planned for M08.",
          "evidence": "activity-59cb863d036e52ebefe01bca1bf56322"
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Exports alarms and timers and imports them into a new installation.",
          "evidence": "activity-b501985a330d363522617498c70dfa7a"
        },
        "Persistence": {
          "result": "Observed",
          "note": "The dark theme is still there after reopening.",
          "evidence": "activity-ee4fdece214d790af275536f2331e0bb"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window.",
          "evidence": "activity-caa4f4ecf52f8cfabea8a122d7ba4cfa"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Survives losing focus and closes cleanly.",
          "evidence": "activity-caa4f4ecf52f8cfabea8a122d7ba4cfa"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "com.bnyro.clock",
      "package": "com.bnyro.clock",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Clock You",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "13.0",
      "minSdk": [
        "23"
      ],
      "targetSdk": [
        "37"
      ],
      "sha256": "0f07bfefd186c33ee21cd0f43ae3fe4f3a57b643083979d68146be261a4adc23",
      "reason": "Passed the full battery. Limit: a ringing alarm is silent until audio arrives in M08.",
      "date": "2026-12-22",
      "reports": 0,
      "icon": "https://f-droid.org/repo/com.bnyro.clock/en-US/icon_6PxGKZDqfhBe7uuX9dlmizPE7bZVwScK9-Jr5Bdv-mM%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/com.bnyro.clock/",
      "iconSha256": "e8fc462990ea7e105eeeeb97f5d9668b33c4edb655c1270af7e26be4176ffa63",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-7223dbbf84b4b1e5c2d1c0066857c6d2"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-7223dbbf84b4b1e5c2d1c0066857c6d2"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Alarms and settings draw correctly.",
          "evidence": "activity-82a2b8f4ee2d6f676a066bf1c09ecb5d"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types an alarm name with accents.",
          "evidence": "activity-7223dbbf84b4b1e5c2d1c0066857c6d2"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Buttons, tabs and the time wheel work.",
          "evidence": "activity-8cb1d13dfbde90fab7c4ca08ade5c9ae"
        },
        "Audio": {
          "result": "Failed",
          "note": "An alarm opens its screen on time but makes no sound. Audio playback is planned for M08.",
          "evidence": "activity-bad9059917e01371aeb6d493a538a0c9"
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Exports a backup to the Mac and restores it in a new installation.",
          "evidence": "activity-d67cfd88257a9ca9ad1a6692a9f9a443"
        },
        "Persistence": {
          "result": "Observed",
          "note": "Alarms, language and theme are still there after reopening.",
          "evidence": "activity-597e5c63bbaf330ba250dbbe74b159ed"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window.",
          "evidence": "activity-7223dbbf84b4b1e5c2d1c0066857c6d2"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "The stopwatch keeps counting while minimized, and a finished timer opens its alert.",
          "evidence": "activity-c521816eb66384044f541c7f9dbad875"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.solovyev.android.calculator",
      "package": "org.solovyev.android.calculator",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Calculator++",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "2.3.3",
      "minSdk": [
        "21"
      ],
      "targetSdk": [
        "33"
      ],
      "sha256": "b11ac882806116f6c0628fab67bf5e47af162dde293e825b5fd0e307d281fc00",
      "reason": "Passed the full battery on QuickCore.",
      "date": "2026-12-22",
      "reports": 0,
      "icon": "assets/app-icons/org.solovyev.android.calculator.png",
      "iconSource": "Original APK launcher resource",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-816f045893131aeff043dad2dc3c2b68"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens its first-run guide, then the calculator.",
          "evidence": "activity-816f045893131aeff043dad2dc3c2b68"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Settings, converter and About draw correctly.",
          "evidence": "activity-ec57f4a975002319f2b2c25231278f9d"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types (7+8)*3, gets 45, then selects, copies and pastes it.",
          "evidence": "activity-9a2f9f2538c342b42214d189cc649e85"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Keys, menus, dialogs and the result menu work.",
          "evidence": "activity-d22da26b2584b604fe2df6d05d448b3e"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Not applicable",
          "note": "The app does not open or save user files."
        },
        "Persistence": {
          "result": "Observed",
          "note": "The expression, history, language and theme are still there after reopening.",
          "evidence": "activity-02341687f777dad964556eb4ef17a463"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window and back.",
          "evidence": "activity-02341687f777dad964556eb4ef17a463"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Survives losing focus and minimizing, and closes cleanly.",
          "evidence": "activity-02341687f777dad964556eb4ef17a463"
        },
        "GPU acceleration": {
          "result": "Observed",
          "note": "Plots x^2 and drags the graph with OpenGL ES 1.1.",
          "evidence": "activity-d22da26b2584b604fe2df6d05d448b3e"
        }
      }
    },
    {
      "id": "de.justquitstudios.fluttermcsweepy",
      "package": "de.justquitstudios.fluttermcsweepy",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Flutter McSweepy",
      "category": "Games",
      "framework": "Flutter",
      "status": "Perfect",
      "kind": "Application session",
      "version": "1.1.0",
      "minSdk": [
        "21"
      ],
      "targetSdk": [
        "35"
      ],
      "sha256": "c701af040deb2d3ae73c0cdc01a2dacbe637056e68f37e40dd1570c115258fde",
      "reason": "Passed the full battery on QuickCore, with rounds won and lost.",
      "date": "2026-12-22",
      "reports": 0,
      "images": [
        "apps/mcsweepy-first.png",
        "apps/mcsweepy-second.png"
      ],
      "captions": [
        "First tile opened",
        "Second tile opened"
      ],
      "icon": "assets/app-icons/de.justquitstudios.fluttermcsweepy.png",
      "iconSource": "Original APK launcher resource",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-f41952b18ff325198a1815ee8f0800d2"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws the board.",
          "evidence": "activity-f41952b18ff325198a1815ee8f0800d2"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Board and opened tiles draw correctly.",
          "evidence": "activity-f41952b18ff325198a1815ee8f0800d2"
        },
        "Keyboard": {
          "result": "Not applicable",
          "note": "The game has no text field."
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Tiles open with a click and a long press places a flag.",
          "evidence": "activity-7d4f1fd05767557c4853362c664ab7ac"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Not applicable",
          "note": "The app does not open or save user files."
        },
        "Persistence": {
          "result": "Not applicable",
          "note": "The game does not save rounds. It starts a new board when reopened (activity-60527735)."
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The board adapts to a narrow window and starts a new round.",
          "evidence": "activity-f41952b18ff325198a1815ee8f0800d2"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "The flag survives losing focus and minimizing. Closes cleanly.",
          "evidence": "activity-7d4f1fd05767557c4853362c664ab7ac"
        },
        "GPU acceleration": {
          "result": "Observed",
          "note": "Flutter draws through OpenGL ES 3.0, translated to Metal by ANGLE.",
          "evidence": "activity-f41952b18ff325198a1815ee8f0800d2"
        }
      }
    },
    {
      "id": "com.ferrarid.converterpro",
      "package": "com.ferrarid.converterpro",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Converter NOW",
      "category": "Utilities",
      "framework": "Flutter",
      "status": "Perfect",
      "kind": "Application session",
      "version": "4.7.0",
      "minSdk": [
        "24"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "db227b14a962a662d6463da1b2a5ed429142e6e493d7ca63a864b2770327fd56",
      "reason": "Passed the full battery on QuickCore. Live currency rates need networking (M11).",
      "date": "2026-12-22",
      "reports": 0,
      "icon": "https://f-droid.org/repo/com.ferrarid.converterpro/en-US/icon_uEY19YPU2bitb3rf66SjA7qD7wzw_gsvgZZtW15O1Lg%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/com.ferrarid.converterpro/",
      "iconSha256": "b84635f583d4d9b8ad6f7adfeba4a303ba83ef0cf0fe0b2f81966d5b5e4ed4b8",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-37c2ab96c1c35b44b4b0326b8c30c1f7"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens. The first opening is slow while shaders compile.",
          "evidence": "activity-37c2ab96c1c35b44b4b0326b8c30c1f7"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Unit lists, side menu and settings draw correctly.",
          "evidence": "activity-a4b93d9a3c4facb063d94072a7df0911"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types, selects, cuts and pastes a length, and every unit updates.",
          "evidence": "activity-f904b5a93d925d2322c09429933f6b90"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Tiles, side menu and scrolling work.",
          "evidence": "activity-37c2ab96c1c35b44b4b0326b8c30c1f7"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Partial",
          "note": "Rates are not updated. The app shows a warning and its built-in rates. Network access is planned for M11.",
          "evidence": "activity-d17c3458e9dc62da9f2c6448c82513db"
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Exports its settings to the share picker of the Mac and imports a file.",
          "evidence": "activity-92804ec0aba8922601001d534c1a1ac7"
        },
        "Persistence": {
          "result": "Observed",
          "note": "Theme, language and settings are still there after reopening.",
          "evidence": "activity-84013c2dc0e64f1109ae8f8580d537f5"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window and back.",
          "evidence": "activity-f904b5a93d925d2322c09429933f6b90"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Survives losing focus and minimizing, and closes cleanly. Back leaves the side menu open, as on Android.",
          "evidence": "activity-f904b5a93d925d2322c09429933f6b90"
        },
        "GPU acceleration": {
          "result": "Observed",
          "note": "Flutter draws through OpenGL ES 3.0, translated to Metal by ANGLE.",
          "evidence": "activity-37c2ab96c1c35b44b4b0326b8c30c1f7"
        }
      }
    },
    {
      "id": "de.salomax.currencies",
      "package": "de.salomax.currencies",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Currencies",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Partial",
      "kind": "Application session",
      "version": "1.23.0",
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "35"
      ],
      "sha256": "6269fac8d01c85aaa3c99ce6467f908e817e3e209eb3dfe274dd305328b6f1c5",
      "reason": "Opens and reports the missing connection. Loading rates needs networking, planned for M11.",
      "date": "2026-12-22",
      "reports": 0,
      "icon": "https://f-droid.org/repo/de.salomax.currencies/en-US/icon_Jf1fgXgA5uWjQHnzZFuTq6c2nfXOJtgPKbrV8ewNbk8%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/de.salomax.currencies/",
      "iconSha256": "25fd5f817800e6e5a34079f3645b93aba7369df5ce26d80f29bad5f1ec0d6e4f",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-f81a060035555da5849a986975ba358c"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen.",
          "evidence": "activity-f81a060035555da5849a986975ba358c"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Keypad, menus and settings draw correctly.",
          "evidence": "activity-f81a060035555da5849a986975ba358c"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types 12 with the Mac keyboard.",
          "evidence": "activity-34afde564e700250acf18d010a655337"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Keys, menus, switches and scrolling work.",
          "evidence": "activity-f81a060035555da5849a986975ba358c"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature."
        },
        "Networking": {
          "result": "Failed",
          "note": "Rates do not load: \"Couldn't connect to the server\". Network access is planned for M11.",
          "evidence": "activity-34afde564e700250acf18d010a655337"
        },
        "Filesystem": {
          "result": "Not applicable",
          "note": "The app does not open or save user files."
        },
        "Persistence": {
          "result": "Observed",
          "note": "A changed setting is still there after reopening.",
          "evidence": "activity-c31a5e8a137de517b04056f62e4536d5"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to a narrow window.",
          "evidence": "activity-f81a060035555da5849a986975ba358c"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Returns from settings, survives losing focus and closes cleanly.",
          "evidence": "activity-f81a060035555da5849a986975ba358c"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.fossify.musicplayer",
      "package": "org.fossify.musicplayer",
      "abi": [
        "arm64-v8a"
      ],
      "origin": "F-Droid",
      "name": "Fossify Music Player",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Broken",
      "kind": "Application session",
      "version": "1.8.6",
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "bdc2adc4e75399838eebda71b53906902ab7db2df8674d9f8700bb85b17c7b92",
      "reason": "Closes while opening. It needs the media session and audio playback, planned for M08.",
      "date": "2026-12-22",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.musicplayer/en-US/icon_zzf2uvu5LZyKQfhABXa1teA7OM6nT8AP73RNxobt6xs%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.musicplayer/",
      "iconSha256": "cf37f6bafbb92d9c8a41f8400576b5b5e03b38cea74fc00fef744dc686edeb1b",
      "checks": {
        "Installation": {
          "result": "Partial",
          "note": "Aether checked the APK and installed it, but the app closes while opening.",
          "evidence": "activity-7e6b08c00ea959ff4913c60f96908a73"
        },
        "Startup": {
          "result": "Failed",
          "note": "Closes while opening: Android's media session service is missing. It is planned for M08.",
          "evidence": "activity-7e6b08c00ea959ff4913c60f96908a73"
        },
        "Rendering": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening."
        },
        "Audio": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening. Playback is planned for M08."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening."
        },
        "Persistence": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening."
        },
        "Application lifecycle": {
          "result": "Failed",
          "note": "The app closes by itself with an error while opening.",
          "evidence": "activity-7e6b08c00ea959ff4913c60f96908a73"
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "Not reached: the app closes while opening."
        }
      }
    },
    {
      "id": "net.gsantner.markor",
      "name": "Markor",
      "category": "Productivity",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "2026.10.0",
      "package": "net.gsantner.markor",
      "abi": [],
      "minSdk": [
        "21"
      ],
      "targetSdk": [
        "35"
      ],
      "sha256": "c29412e02d03e4f0511746a1bcef48c6b73fc1f70c1024fbf04903b0b3f4c485",
      "origin": "F-Droid",
      "reason": "Passed the full battery. Limit: the HTML preview needs a WebView, planned for M16, and closes the app for now.",
      "date": "2026-12-23",
      "reports": 0,
      "icon": "https://f-droid.org/repo/net.gsantner.markor/en-US/icon_jm7Yt2QTE4iuxQp_T98o-PSJ4m6GPzmawSrx99KYiE8%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/net.gsantner.markor/",
      "iconSha256": "8e6ed8b764131388aec50a7f4fdf28f8f489e26e863f399ac12af1f7d298884f",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-9f39d09eb296f60df7cf519470efc937"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and draws its first screen. Median of 3.2 seconds in five runs.",
          "evidence": "activity-0c847fbdeca85584462c5101705c6736"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Files, editor, menus, settings and dark theme draw correctly. The HTML preview does not work yet.",
          "evidence": "activity-0c847fbdeca85584462c5101705c6736"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types with accents, selects, copies and pastes.",
          "evidence": "activity-d39f93e9c13b84821c4996ee2df1dc3a"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Buttons, tabs, menus, long press and scrolling work.",
          "evidence": "activity-a56ec82ebf9e74b9e4c287759b8239b5"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app does not play sound."
        },
        "Networking": {
          "result": "Not verified",
          "note": "Links inside the preview need a WebView, planned for M16."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Creates, renames, deletes, searches and imports files in shared storage.",
          "evidence": "activity-3a2db8b8c611e2a408ae949508033bd1"
        },
        "Persistence": {
          "result": "Observed",
          "note": "Notes, theme and language are kept after reopening.",
          "evidence": "activity-e7ed53ae20c36059e426d6e4ceed99a4"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "Adapts to a narrow window and to full screen.",
          "evidence": "activity-7a109e500691c74ed8699efc572ff119"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Survives minimizing and losing focus, and closes normally.",
          "evidence": "activity-7a109e500691c74ed8699efc572ff119"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.fossify.gallery",
      "name": "Fossify Gallery",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "1.14.3",
      "package": "org.fossify.gallery",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "2d330eda61579d2ae499bc2accab6e4d6bb77de96d2877ff90e481fac96e1b76",
      "origin": "F-Droid",
      "reason": "Passed the full battery. Limit: videos open and show their length, but no picture or sound until M08.",
      "date": "2026-12-23",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.gallery/en-US/icon_PacTnoui8YxLsg0xPUkfzomGKFZemSHSr4p2qqrTn1Q%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.gallery/",
      "iconSha256": "3da7139e8ba2f18c4bb20d313d491fce898628565e9921d2af8a76aaaad39f54",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-fde8f9878a675a047ebab2fd1871f76b"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and lists the folders. Median of 4.3 seconds in five runs.",
          "evidence": "activity-9a30bc09d876bb4104f78330886cccd3"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Photos, animated GIFs, the editor and the dark theme draw correctly. Videos show no picture yet.",
          "evidence": "activity-c95d34271b647521cfe1e6e16167ae67"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types a search with an accent.",
          "evidence": "activity-fde8f9878a675a047ebab2fd1871f76b"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Taps, long press, swipes and menus work.",
          "evidence": "activity-9a30bc09d876bb4104f78330886cccd3"
        },
        "Audio": {
          "result": "Not verified",
          "note": "Video sound needs audio output, planned for M08."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Shows, edits, copies, moves and deletes photos in the shared storage.",
          "evidence": "activity-270a46a9fe977c5512c83cb2d5490e79"
        },
        "Persistence": {
          "result": "Observed",
          "note": "Files, theme and language are kept after reopening.",
          "evidence": "activity-026537bab302911c429611900c6db4c6"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to narrow, short and full screen windows.",
          "evidence": "activity-c95d34271b647521cfe1e6e16167ae67"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Resizes, goes full screen, survives minimizing and losing focus, and closes normally.",
          "evidence": "activity-c95d34271b647521cfe1e6e16167ae67"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.fossify.filemanager",
      "name": "Fossify File Manager",
      "category": "Files",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "1.6.5",
      "package": "org.fossify.filemanager",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "ba653eade09420992b7d0168febf2bf2b7c0b5392c0c1199a5c2a752d20dc9f4",
      "origin": "F-Droid",
      "reason": "Passed the full battery, sharing its files with other apps.",
      "date": "2026-12-23",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.filemanager/en-US/icon_IjcgJgPCk3zYIJ99OnzDV7ERXk0Ghdq5aBNEeeZwrEU%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.filemanager/",
      "iconSha256": "2237202603c2937cd8209f7d3a7cc357b1115e4d0685dab968134479e670ac45",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-4d383d962ae620f9b666f96c287a4220"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and lists the shared storage. Median of 3.7 seconds in five runs.",
          "evidence": "activity-8bb32c1829204cf73ea0b5fa87a8a6b9"
        },
        "Rendering": {
          "result": "Observed",
          "note": "List, grid, editor, settings and dark theme draw correctly.",
          "evidence": "activity-321fd3e17ef5d841f817e14153e7a76a"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types names and text with accents, and searches.",
          "evidence": "activity-fe421f79e552940bb8519978d2a86883"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Taps, long press, menus and dialogs work.",
          "evidence": "activity-8bb32c1829204cf73ea0b5fa87a8a6b9"
        },
        "Audio": {
          "result": "Not applicable",
          "note": "The app has no sound feature of its own."
        },
        "Networking": {
          "result": "Not applicable",
          "note": "The app does not ask for network access."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Creates, edits, copies, moves, deletes, zips and extracts files. Markor opens a text saved here.",
          "evidence": "activity-fe421f79e552940bb8519978d2a86883"
        },
        "Persistence": {
          "result": "Observed",
          "note": "Files, theme and language are kept after reopening.",
          "evidence": "activity-d9b57fafe9f2e5daa028957af53a9fc1"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "The layout adapts to narrow, short and full screen windows.",
          "evidence": "activity-138912b0ca4b7c0a61ce00a1a81916a0"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Resizes, goes full screen, survives minimizing and losing focus, and closes normally.",
          "evidence": "activity-138912b0ca4b7c0a61ce00a1a81916a0"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The app draws with Android's Canvas. Aether renders it on the GPU through Metal."
        }
      }
    },
    {
      "id": "org.videolan.vlc",
      "name": "VLC",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Perfect",
      "kind": "Application session",
      "version": "3.7.2",
      "package": "org.videolan.vlc",
      "abi": [
        "arm64-v8a"
      ],
      "minSdk": [
        "17"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "e748c3e0bb9ec447f3e49f71d5c73e0b48c2c0309faa7fb79806d3afb5601b66",
      "origin": "F-Droid",
      "reason": "Passed the full battery. Limits: no sound and no video thumbnails until M08.",
      "date": "2026-12-25",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.videolan.vlc/en-US/icon_yAfSvPRJukZzMMfUzvbYqwaD1XmHXNtiPBtuPVHW-6s%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.videolan.vlc/",
      "iconSha256": "c807d2bcf449ba467330c7d4cef6d8ab0683d579875cdb623c1b6e3d51d6fbab",
      "inspection": {
        "version": "3.7.2",
        "sha256": "e748c3e0bb9ec447f3e49f71d5c73e0b48c2c0309faa7fb79806d3afb5601b66",
        "date": "2026-12-16"
      },
      "milestone": "M07.5",
      "build": "0.23.9 (build 167), not in the public beta",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Aether checked the APK and installed it.",
          "evidence": "activity-748287c33fc6080370dda7253f1c925e"
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and reopens. One measured opening took 5.4 seconds.",
          "evidence": "activity-57f60d4842c27676447a5f11f3b32187"
        },
        "Rendering": {
          "result": "Observed",
          "note": "Video, controls, menus, settings and black theme draw correctly. Thumbnails of videos are missing.",
          "evidence": "activity-cf0cb3bb73c392dc31e3d5f1e129395c"
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Types with accents, selects, copies, deletes and pastes.",
          "evidence": "activity-a43c52e5b557e7dc71e074cdffd44cc7"
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Menus, browsing and scrolling work.",
          "evidence": "activity-a43c52e5b557e7dc71e074cdffd44cc7"
        },
        "Audio": {
          "result": "Not verified",
          "note": "There is no audio output yet. Planned for M08."
        },
        "Networking": {
          "result": "Not verified",
          "note": "Network streams were not part of the battery."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Plays an MKV file, with seeking, from shared storage.",
          "evidence": "activity-cf0cb3bb73c392dc31e3d5f1e129395c"
        },
        "Persistence": {
          "result": "Observed",
          "note": "The black theme and the language are kept after reopening.",
          "evidence": "activity-4a1e53821d125d78f52612fc2775e364"
        },
        "Window resizing": {
          "result": "Observed",
          "note": "Adapts to a resized window and to full screen.",
          "evidence": "activity-57f60d4842c27676447a5f11f3b32187"
        },
        "Application lifecycle": {
          "result": "Observed",
          "note": "Loses focus, closes and reopens normally.",
          "evidence": "activity-24c7a12c08830f2b5360f5157994461f"
        },
        "GPU acceleration": {
          "result": "Not applicable",
          "note": "The interface draws with Android's own renderer. Aether presents it through Metal."
        }
      }
    },
    {
      "id": "me.zhanghai.android.files",
      "name": "Material Files",
      "category": "Files",
      "framework": "Android / Native",
      "status": "Usable",
      "kind": "Laboratory run",
      "version": "1.7.5",
      "package": "me.zhanghai.android.files",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "23"
      ],
      "targetSdk": [
        "36"
      ],
      "origin": "F-Droid",
      "reason": "Manages files, folders and zip archives in the laboratory. The FTP server does not start. Sharing and language still need a check.",
      "date": "2026-12-27",
      "reports": 0,
      "icon": "https://f-droid.org/repo/me.zhanghai.android.files/en-US/icon_BFY8kIAZkrB0kKwXt1uVDgghMociormUlcOIedEh2mA%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/me.zhanghai.android.files/",
      "iconSha256": "04563c90801992b07490ac17b75b950e0821328722a2b99495c38879d121da60",
      "inspection": {
        "version": "1.7.5",
        "sha256": "2fe900bf43d725b655008d438f5ca46d0da0f301e3784403b5b96c3fc2df6e8a",
        "date": "2026-12-16"
      },
      "milestone": "M07.5",
      "build": "0.23.56 (build 214)",
      "source": "tasks/187-ecossistema-google.md",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens to the file list."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Lists, menus, drawer, settings and dark mode were checked in captures."
        },
        "Keyboard": {
          "result": "Observed",
          "note": "Names typed for new files and folders."
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Menus, selection, moving and sorting work."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Partial",
          "note": "The FTP server cannot listen for connections yet."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Creates, renames, copies, moves, zips, extracts and deletes files."
        },
        "Persistence": {
          "result": "Observed",
          "note": "Sort order and dark mode are kept after reopening."
        },
        "Window resizing": {
          "result": "Observed",
          "note": "Resizing was checked."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      }
    },
    {
      "id": "com.ichi2.anki",
      "name": "AnkiDroid",
      "package": "com.ichi2.anki",
      "framework": "Android / WebView",
      "version": "F-Droid build",
      "abi": [],
      "date": "2026-12-28",
      "reports": 0,
      "origin": "F-Droid",
      "category": "Education",
      "milestone": "M07.5",
      "kind": "Laboratory run",
      "status": "Usable",
      "build": "0.23.68 (build 226)",
      "source": "tasks/226-webview-nativa.md",
      "reason": "Creates, previews and reviews cards in the laboratory. Import, export, backup, theme and media were not tested.",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and reopens."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Card preview, review, browser, statistics and settings draw."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "Import, export and backup were not tested."
        },
        "Persistence": {
          "result": "Observed",
          "note": "Decks and cards are kept after reopening."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      },
      "icon": "https://f-droid.org/repo/com.ichi2.anki/en-US/icon_VE0ysf8rdK-8bnOG2EmdljR6CgRc0tru3v1tCFCTy0c%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/com.ichi2.anki/",
      "iconSha256": "544d32b1ff2b74afbc6e7386d8499d96347a0a045cd2daeedefd6d085093cb47"
    },
    {
      "id": "com.adilhanney.saber",
      "name": "Saber",
      "package": "com.adilhanney.saber",
      "framework": "Flutter",
      "version": "1.37.1",
      "abi": [],
      "date": "2026-12-28",
      "reports": 0,
      "origin": "F-Droid",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Laboratory run",
      "status": "Usable",
      "build": "0.23.69 (build 227)",
      "source": "docs/progress/engineering-log.md",
      "reason": "Creates, draws, saves and reopens a note in the laboratory. Export, import, theme and language were not tested.",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens to its first screen."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Drawings appear on the page."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Observed",
          "note": "Draws with the pointer."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "Export and import were not tested."
        },
        "Persistence": {
          "result": "Observed",
          "note": "A saved note reopens."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      },
      "icon": "https://f-droid.org/repo/com.adilhanney.saber/en-US/icon_UUwDbjN3ATfP5KaLCDsrxueCTUCp96iXB401Y-Qalog%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/com.adilhanney.saber/",
      "iconSha256": "514c036e33770137cfe4a68b083b2bc6e7824d40a9f7a897078d3563e41a9688"
    },
    {
      "id": "org.wikipedia",
      "name": "Wikipedia",
      "category": "Education",
      "framework": "Android / WebView",
      "status": "Usable",
      "kind": "Laboratory run",
      "version": "Play Store build",
      "package": "org.wikipedia",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "24"
      ],
      "targetSdk": [
        "37"
      ],
      "origin": "Google Play",
      "reason": "Articles, search, tabs, languages, settings and saved articles without a network work in the laboratory. Sharing was not tested.",
      "date": "2026-12-28",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.wikipedia/en-US/icon_Z9wprwa6ZGVuIVGDvXIrqKTMPNP-9xliVcQ9RN9eOvs%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.wikipedia/",
      "iconSha256": "67dc29af06ba64656e215183bd722ba8a4cc3cd3fef7196255c43d44df5e3afb",
      "inspection": {
        "version": "r/50622-r-2026-12-02",
        "sha256": "16741bce50de62cd50dee015d4ff1d48708aabd5233760d36b3601903e37212f",
        "date": "2026-12-16"
      },
      "milestone": "M07.5",
      "build": "0.23.70 (build 228)",
      "source": "docs/progress/engineering-log.md",
      "checks": {
        "Installation": {
          "result": "Observed",
          "note": "Installed from three APKs delivered by the original Play Store. The confirmation came from the command line."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and continues past the welcome screen."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Articles, pictures, contents and dark theme draw."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "A real keyboard with the window in front was not tested."
        },
        "Mouse and touch": {
          "result": "Partial",
          "note": "Links, menus and scrolling work in scripted sessions. A real trackpad was not tested."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Observed",
          "note": "Loads articles and reports a missing connection."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Persistence": {
          "result": "Observed",
          "note": "A saved article opens with pictures and no network."
        },
        "Window resizing": {
          "result": "Observed",
          "note": "Resizing was checked."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      }
    },
    {
      "id": "org.fdroid.fdroid",
      "name": "F-Droid",
      "package": "org.fdroid.fdroid",
      "framework": "Android / Native",
      "version": "2.0.3",
      "abi": [],
      "date": "2026-12-28",
      "reports": 0,
      "origin": "F-Droid",
      "category": "App stores",
      "milestone": "M07.5",
      "kind": "Laboratory run",
      "status": "Usable",
      "build": "0.23.66 (build 224)",
      "source": "tasks/evidencias/205/README.md",
      "reason": "Indexes, searches, downloads and installs an app in the laboratory. Updates, removal, theme and language were not tested.",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens and builds its catalogue."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Search, app pages, pictures, repositories and settings draw."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Observed",
          "note": "Indexed 5,184 apps and downloaded one."
        },
        "Filesystem": {
          "result": "Partial",
          "note": "One app was installed. The confirmation came from the command line, not from a click in Aether Installer."
        },
        "Persistence": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      },
      "icon": "https://f-droid.org/repo/org.fdroid.fdroid/en-US/icon_0slNR8J9edqDZDoyWABFZrqQONU9EyiNVwM6B3Jui_Q%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fdroid.fdroid/",
      "iconSha256": "d2c94d47c27d79da83643a3258004566ba9038d53d13288d57033a07726e8bf4"
    },
    {
      "id": "com.android.vending",
      "name": "Google Play Store",
      "package": "com.android.vending",
      "framework": "Android / Native",
      "version": "29.2.15",
      "abi": [],
      "date": "2026-12-28",
      "reports": 0,
      "origin": "Google original",
      "category": "App stores",
      "milestone": "M07.5",
      "kind": "Laboratory run",
      "status": "Partial",
      "build": "0.23.63 (build 221)",
      "source": "tasks/evidencias/238/README.md",
      "reason": "The original store opens, signs in, downloads and installs a free app, in the laboratory only. Aether does not distribute it.",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens to its home page."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Home, search and app pages draw."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Observed",
          "note": "Signs in through microG, searches and downloads."
        },
        "Filesystem": {
          "result": "Partial",
          "note": "Free apps installed in single runs, confirmed from the command line. Updates and removal were not tested."
        },
        "Persistence": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      },
      "iconSource": "No verified icon available"
    },
    {
      "id": "de.danoeh.antennapod",
      "name": "AntennaPod",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Partial",
      "kind": "Laboratory run",
      "version": "3.13.0",
      "package": "de.danoeh.antennapod",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "23"
      ],
      "targetSdk": [
        "36"
      ],
      "origin": "F-Droid",
      "reason": "Subscribes, downloads and plays episodes in the laboratory, without sound. Audio output is planned for M08.",
      "date": "2026-12-28",
      "reports": 0,
      "icon": "https://f-droid.org/repo/de.danoeh.antennapod/en-US/icon_w44b41PyuNt3pI7Gh8zYHJrWgu__3HT7YSWZtttfenk%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/de.danoeh.antennapod/",
      "iconSha256": "c38e1be353f2b8db77a48ec687ccd81c9ad682efffdc74fb612599b6db5f7a79",
      "inspection": {
        "version": "3.13.0",
        "sha256": "61ebc5e7fba80c671e227363dd43b62ee0a1b572a5dcb66593877a9131765b95",
        "date": "2026-12-16"
      },
      "milestone": "M07.5",
      "build": "0.23.66 (build 224)",
      "source": "tasks/187-ecossistema-google.md",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens to its first screen."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Search, episodes, notes, statistics and settings draw."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Failed",
          "note": "The player advances, but there is no sound. Planned for M08."
        },
        "Networking": {
          "result": "Observed",
          "note": "Searches, subscribes and downloads episodes of 70 and 91 MB."
        },
        "Filesystem": {
          "result": "Observed",
          "note": "Downloaded episodes are saved and deleted."
        },
        "Persistence": {
          "result": "Partial",
          "note": "The theme is kept."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "Background playback was not tested."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      }
    },
    {
      "id": "org.schabi.newpipe",
      "name": "NewPipe",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Partial",
      "kind": "Laboratory run",
      "version": "0.29.3",
      "package": "org.schabi.newpipe",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "23"
      ],
      "targetSdk": [
        "35"
      ],
      "origin": "F-Droid",
      "reason": "Searches and opens video pages with comments in the laboratory. Video and sound wait for M08.",
      "date": "2026-12-28",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.schabi.newpipe/en-US/icon_OHy4y1W-fJCNhHHOBCM9V_cxZNJJgbcNkB-x7UDTY9Q%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.schabi.newpipe/",
      "iconSha256": "387cb8cb55be7c908d8471ce04233d57f73164d24981b70d901fb1ed40d363d4",
      "inspection": {
        "version": "0.29.3",
        "sha256": "576228432fd261ab3d34b30ea9d5a23b3d53022e18c98f5b5e2e18b885988f05",
        "date": "2026-12-16"
      },
      "milestone": "M07.5",
      "build": "0.23.66 (build 224)",
      "source": "tasks/187-ecossistema-google.md",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens to its first screen."
        },
        "Rendering": {
          "result": "Partial",
          "note": "Tabs, video pages, comments and settings draw. The video does not play yet."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Not verified",
          "note": "Planned for M08."
        },
        "Networking": {
          "result": "Observed",
          "note": "Search and video pages load from the network."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "Downloading a video was not tested."
        },
        "Persistence": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      }
    },
    {
      "id": "com.google.android.gm",
      "name": "Gmail",
      "package": "com.google.android.gm",
      "framework": "Android / Native",
      "version": "Code 63090659",
      "abi": [],
      "date": "2026-12-27",
      "reports": 0,
      "origin": "Google original",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Laboratory run",
      "status": "Boots",
      "build": "Unnumbered laboratory build",
      "source": "tasks/evidencias/235/README.md",
      "reason": "Opens the inbox of an account, in the laboratory only. Reading and sending mail were not tested.",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Goes from the welcome screen to the inbox in one session."
        },
        "Rendering": {
          "result": "Partial",
          "note": "The inbox was seen. Other screens were not."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Partial",
          "note": "The inbox loads. Sending was not tested."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Persistence": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      },
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.docs",
      "name": "Google Drive",
      "package": "com.google.android.apps.docs",
      "framework": "Android / Native",
      "version": "Code 212668145",
      "abi": [],
      "date": "2026-12-27",
      "reports": 0,
      "origin": "Google original",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Laboratory run",
      "status": "Boots",
      "build": "Unnumbered laboratory build",
      "source": "tasks/evidencias/236/README.md",
      "reason": "Signs in and lists the files of an account, in the laboratory only. Nothing beyond opening was tested.",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opened in two runs."
        },
        "Rendering": {
          "result": "Partial",
          "note": "The file list was seen. Other screens were not."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Partial",
          "note": "Lists files. Uploads and changes were not tested."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Persistence": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      },
      "iconSource": "No verified icon available"
    },
    {
      "id": "net.thunderbird.android",
      "name": "Thunderbird",
      "package": "net.thunderbird.android",
      "framework": "Android / Native",
      "version": "26.1",
      "abi": [],
      "date": "2026-12-28",
      "reports": 0,
      "origin": "F-Droid",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Laboratory run",
      "status": "Boots",
      "build": "0.23.70 (build 228)",
      "source": "tasks/187-ecossistema-google.md",
      "reason": "Opens up to account setup in the laboratory. No mail account was used, so reading and sending mail were not tested.",
      "checks": {
        "Installation": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Startup": {
          "result": "Observed",
          "note": "Opens to the welcome screen."
        },
        "Rendering": {
          "result": "Observed",
          "note": "Welcome, account setup and import screens draw."
        },
        "Keyboard": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Mouse and touch": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Audio": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Networking": {
          "result": "Not verified",
          "note": "Needs a mail account."
        },
        "Filesystem": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Persistence": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Window resizing": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "Application lifecycle": {
          "result": "Not verified",
          "note": "No recorded result."
        },
        "GPU acceleration": {
          "result": "Not verified",
          "note": "No recorded result."
        }
      },
      "icon": "https://f-droid.org/repo/net.thunderbird.android/en-US/icon_llBuXRxsJFITCCuDze-ENOPa1J_HFZLudN5K3gU-xiU%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/net.thunderbird.android/",
      "iconSha256": "96506e5d1c6c245213082b83cdef8434e3dad49fc71592ee74de4ade053ec625"
    },
    {
      "id": "com.google.android.calculator",
      "name": "Google Calculator",
      "package": "com.google.android.calculator",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.deskclock",
      "name": "Google Clock",
      "package": "com.google.android.deskclock",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.calendar",
      "name": "Google Calendar",
      "package": "com.google.android.calendar",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.contacts",
      "name": "Google Contacts",
      "package": "com.google.android.contacts",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.keep",
      "name": "Google Keep - Notes and lists",
      "package": "com.google.android.keep",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.nbu.files",
      "name": "Files by Google",
      "package": "com.google.android.apps.nbu.files",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.tasks",
      "name": "Google Tasks",
      "package": "com.google.android.apps.tasks",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.translate",
      "name": "Google Translate",
      "package": "com.google.android.apps.translate",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.authenticator2",
      "name": "Google Authenticator",
      "package": "com.google.android.apps.authenticator2",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.inputmethod.latin",
      "name": "Gboard - the Google Keyboard",
      "package": "com.google.android.inputmethod.latin",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Utilities",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.docs.editors.docs",
      "name": "Google Docs",
      "package": "com.google.android.apps.docs.editors.docs",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.docs.editors.sheets",
      "name": "Google Sheets",
      "package": "com.google.android.apps.docs.editors.sheets",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.docs.editors.slides",
      "name": "Google Slides",
      "package": "com.google.android.apps.docs.editors.slides",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.photos",
      "name": "Google Photos",
      "package": "com.google.android.apps.photos",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.subscriptions.red",
      "name": "Google One",
      "package": "com.google.android.apps.subscriptions.red",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.classroom",
      "name": "Google Classroom",
      "package": "com.google.android.apps.classroom",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.dynamite",
      "name": "Google Chat",
      "package": "com.google.android.apps.dynamite",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.magazines",
      "name": "Google News - Daily Headlines",
      "package": "com.google.android.apps.magazines",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Productivity",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.youtube",
      "name": "YouTube",
      "package": "com.google.android.youtube",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Media",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.youtube.music",
      "name": "YouTube Music",
      "package": "com.google.android.apps.youtube.music",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Media",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.youtube.creator",
      "name": "YouTube Studio",
      "package": "com.google.android.apps.youtube.creator",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Media",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.youtube.kids",
      "name": "YouTube Kids",
      "package": "com.google.android.apps.youtube.kids",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Media",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.videos",
      "name": "Google TV",
      "package": "com.google.android.videos",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Media",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.books",
      "name": "Google Play Books & Audiobooks",
      "package": "com.google.android.apps.books",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Media",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.cultural",
      "name": "Google Arts & Culture",
      "package": "com.google.android.apps.cultural",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Media",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.maps",
      "name": "Google Maps",
      "package": "com.google.android.apps.maps",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Navigation",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.mapslite",
      "name": "Google Maps Go",
      "package": "com.google.android.apps.mapslite",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Navigation",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.earth",
      "name": "Google Earth",
      "package": "com.google.earth",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Navigation",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.waze",
      "name": "Waze Navigation & Live Traffic",
      "package": "com.waze",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Navigation",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.android.chrome",
      "name": "Google Chrome",
      "package": "com.android.chrome",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Web and AI",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.googlequicksearchbox",
      "name": "Google",
      "package": "com.google.android.googlequicksearchbox",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Web and AI",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.bard",
      "name": "Google Gemini",
      "package": "com.google.android.apps.bard",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Web and AI",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.ar.lens",
      "name": "Google Lens",
      "package": "com.google.ar.lens",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Web and AI",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.googleassistant",
      "name": "Google Assistant",
      "package": "com.google.android.apps.googleassistant",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Web and AI",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.labs.language.tailwind",
      "name": "Gemini Notebook",
      "package": "com.google.android.apps.labs.language.tailwind",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Web and AI",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.tachyon",
      "name": "Google Meet",
      "package": "com.google.android.apps.tachyon",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.messaging",
      "name": "Google Messages",
      "package": "com.google.android.apps.messaging",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.dialer",
      "name": "Phone by Google",
      "package": "com.google.android.dialer",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.chromecast.app",
      "name": "Google Home",
      "package": "com.google.android.apps.chromecast.app",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.adm",
      "name": "Google’s Find Hub",
      "package": "com.google.android.apps.adm",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.apps.fitness",
      "name": "Google Fit: Activity Tracking",
      "package": "com.google.android.apps.fitness",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.fitbit.FitbitMobile",
      "name": "Google Health (Fitbit)",
      "package": "com.fitbit.FitbitMobile",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.projection.gearhead",
      "name": "Android Auto",
      "package": "com.google.android.projection.gearhead",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.gms",
      "name": "Google Play services",
      "package": "com.google.android.gms",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "System",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Not running. Aether uses microG in the laboratory, and still refuses the original package.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.gsf",
      "name": "Google Services Framework",
      "package": "com.google.android.gsf",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "System",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.play.games",
      "name": "Google Play Games",
      "package": "com.google.android.play.games",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "System",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Nobody has run it in Aether yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "com.google.android.webview",
      "name": "Android System WebView",
      "package": "com.google.android.webview",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Google Play",
      "category": "System",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "This package was not run. In the laboratory, Aether answers WebView with the WebKit of macOS.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "org.thoughtcrime.securesms",
      "name": "Signal",
      "package": "org.thoughtcrime.securesms",
      "framework": "Unknown",
      "version": "—",
      "abi": [],
      "date": "—",
      "reports": 0,
      "origin": "Official site",
      "category": "Communication",
      "milestone": "M07.5",
      "kind": "Planned target",
      "status": "Planned",
      "reason": "Selected for M07.5. Not tested yet.",
      "iconSource": "No verified icon available"
    },
    {
      "id": "ExactCalculator",
      "name": "AOSP Calculator",
      "category": "Utilities",
      "framework": "Android",
      "status": "Untested",
      "kind": "Unavailable artifact",
      "version": "—",
      "package": "Not resolved",
      "abi": [],
      "minSdk": [],
      "targetSdk": [],
      "sha256": "",
      "origin": "AOSP",
      "reason": "Artifact absent from pinned Android image.",
      "date": "2026-12-16",
      "reports": 0,
      "iconSource": "No verified icon available"
    },
    {
      "id": "DeskClock",
      "name": "AOSP Clock",
      "category": "Utilities",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "15",
      "package": "com.android.deskclock",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "30"
      ],
      "sha256": "3835bcefa2970b427cb7451f7a140e9a51adbe7ba88db7b93469842e533f5ab0",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/DeskClock.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "Calendar",
      "name": "AOSP Calendar",
      "category": "Productivity",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "15",
      "package": "com.android.calendar",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "30"
      ],
      "sha256": "38a3a7e3c48e84d3a2f272a0b5090c370cfa450186f273748999ed756acc3611",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Calendar.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "Gallery2",
      "name": "Gallery2",
      "category": "Media",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "1.1.40030",
      "package": "com.android.gallery3d",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "28"
      ],
      "sha256": "cf4bb5364f34b02e7ff3f59e45430ab1ad5ff2d623774e808d786cefdd13556f",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Gallery2.png",
      "iconSource": "Original AOSP APK launcher resource",
      "iconBackground": "#4285f4",
      "iconAdaptive": true
    },
    {
      "id": "DocumentsUI",
      "name": "DocumentsUI",
      "category": "Files",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "15",
      "package": "com.android.documentsui",
      "abi": [],
      "minSdk": [
        "29"
      ],
      "targetSdk": [
        "35"
      ],
      "sha256": "9f401b9d5e1c512f465466ca8a5a8d912a0963f4c5b340d92633edfef8473e6c",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/DocumentsUI.png",
      "iconSource": "Original AOSP APK launcher resource",
      "iconBackground": "#4688f2",
      "iconAdaptive": true
    },
    {
      "id": "Contacts",
      "name": "Contacts",
      "category": "Productivity",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "1.7.34",
      "package": "com.android.contacts",
      "abi": [],
      "minSdk": [
        "34"
      ],
      "targetSdk": [
        "34"
      ],
      "sha256": "a46166cb0de1b9e7f1cfb4da1aee08c7aa5a278b8b8a4e91f66b8a3557a8c907",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Contacts.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "Music",
      "name": "Music",
      "category": "Media",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "15",
      "package": "com.android.music",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "30"
      ],
      "sha256": "1ae9e773f239e56eb26b254228cd1886e070699a42a30baf7ea76c23f7117b7a",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "iconSource": "No verified icon available"
    },
    {
      "id": "SoundRecorder",
      "name": "SoundRecorder",
      "category": "Media",
      "framework": "Android",
      "status": "Untested",
      "kind": "Unavailable artifact",
      "version": "—",
      "package": "Not resolved",
      "abi": [],
      "minSdk": [],
      "targetSdk": [],
      "sha256": "",
      "origin": "AOSP",
      "reason": "Artifact absent from pinned Android image.",
      "date": "2026-12-16",
      "reports": 0,
      "iconSource": "No verified icon available"
    },
    {
      "id": "Settings",
      "name": "Settings",
      "category": "System",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "15",
      "package": "com.android.settings",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "35"
      ],
      "sha256": "6355a201f40f5db8c1fd55e759db422f63c77230886afaf3eddbf7780cbd76a1",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Settings.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "Camera2",
      "name": "Camera2",
      "category": "Media",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "2.0.002",
      "package": "com.android.camera2",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "1000"
      ],
      "sha256": "2143810f40c85291c30c803d86de725475f3126b3e6e4587a3a178961cbf64dc",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Camera2.png",
      "iconSource": "Original AOSP APK launcher resource",
      "iconBackground": "#4285f4",
      "iconAdaptive": true
    },
    {
      "id": "LatinIME",
      "name": "LatinIME",
      "category": "System",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "15",
      "package": "com.android.inputmethod.latin",
      "abi": [],
      "minSdk": [
        "21"
      ],
      "targetSdk": [
        "30"
      ],
      "sha256": "81958f7f1d6c80fd86f63e976baabe76781afa5e7bc7fa40003501f80946ffb3",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/LatinIME.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "Launcher3",
      "name": "Launcher3",
      "category": "System",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "15",
      "package": "com.android.launcher3",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "35"
      ],
      "sha256": "72854d0ae222272438af0932346da30456640860f141f65442b68336002053aa",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Launcher3.png",
      "iconSource": "Original AOSP APK launcher resource",
      "iconBackground": "#e0e0e0",
      "iconAdaptive": true
    },
    {
      "id": "Dialer",
      "name": "Dialer",
      "category": "Communication",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "23.0",
      "package": "com.android.dialer",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "30"
      ],
      "sha256": "b1ed65cde414404325f94b50b5628589cb637d908ae9094815c1113f9395d397",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Dialer.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "Messaging",
      "name": "Messaging",
      "category": "Communication",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "1.0.001",
      "package": "com.android.messaging",
      "abi": [],
      "minSdk": [
        "35"
      ],
      "targetSdk": [
        "24"
      ],
      "sha256": "1528c2e54dd9024b7447226129cbaa5bec0763c0b3b70b7751892172f31b90c3",
      "origin": "AOSP",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Messaging.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "org.fossify.contacts",
      "name": "Fossify Contacts",
      "category": "Productivity",
      "framework": "Android / Native",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "1.6.0",
      "package": "org.fossify.contacts",
      "abi": [
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64"
      ],
      "minSdk": [
        "26"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "6a89be96b5ec39f5e2b11bd61dc7031f4b88261b324ab13af5743fbc62f0cddb",
      "origin": "F-Droid",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.contacts/en-US/icon_KiGiEsSyQLlycwpDjVYUn0jCqGWzHURP4iJQwrFVLGM%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.contacts/",
      "iconSha256": "2a21a212c4b240b972730a438d56149f48c2a865b31d444fe22250c2b1552c63"
    },
    {
      "id": "net.sourceforge.opencamera",
      "name": "Open Camera",
      "category": "Media",
      "framework": "Android",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "1.57",
      "package": "net.sourceforge.opencamera",
      "abi": [],
      "minSdk": [
        "23"
      ],
      "targetSdk": [
        "36"
      ],
      "sha256": "4a9c6d8c98d536e8858bb15c15aa405124e4190a23fe641e6e53cbeb35a930d9",
      "origin": "F-Droid",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/net.sourceforge.opencamera/en-US/icon_9frkGlPo9C52FJi_DpMJOAc-8F_tSLxW2hNmHPLL2yw%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/net.sourceforge.opencamera/",
      "iconSha256": "f5fae41a53e8f42e761498bf0e930938073ef05fed48bc56da13661cf2cbdb2c"
    },
    {
      "id": "org.localsend.localsend_app",
      "name": "LocalSend",
      "category": "Files",
      "framework": "Android / Native",
      "status": "Untested",
      "kind": "Static inspection",
      "version": "1.19.0",
      "package": "org.localsend.localsend_app",
      "abi": [
        "arm64-v8a"
      ],
      "minSdk": [
        "24"
      ],
      "targetSdk": [
        "37"
      ],
      "sha256": "bdc69f794ef493dbcf437f2ba8d959ece1712eff50f3f6274970f11c5bdb1bce",
      "origin": "F-Droid",
      "reason": "Inspected on 16 December. No rated session yet.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.localsend.localsend_app/en-US/icon_dWMGq3-j8OMRJVh9FIZdNi18jl9qo_z2pjjXR-l_oaI%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.localsend.localsend_app/",
      "iconSha256": "756306ab7fa3f0e31125587d14865d362d7c8e5f6aa3fcf6a638d747e97fa1a2"
    },
    {
      "id": "flutter",
      "name": "Flutter Counter",
      "category": "Fixtures",
      "framework": "Flutter",
      "status": "Untested",
      "kind": "Planned fixture",
      "version": "—",
      "package": "—",
      "abi": [],
      "reason": "M07 is not yet validated.",
      "date": "—",
      "reports": 0,
      "origin": "Aether",
      "icon": "assets/aether-mark.png",
      "iconSource": "Aether project mark (controlled fixture identifier)"
    },
    {
      "id": "minecraft",
      "name": "Minecraft",
      "category": "Games",
      "framework": "Unknown",
      "status": "Untested",
      "kind": "Not tested",
      "version": "—",
      "package": "—",
      "abi": [],
      "reason": "No verified execution report.",
      "date": "—",
      "reports": 0,
      "origin": "External",
      "iconSource": "No verified icon available"
    },
    {
      "id": "genshin-impact",
      "name": "Genshin Impact",
      "category": "Games",
      "framework": "Unknown",
      "status": "Untested",
      "kind": "Not tested",
      "version": "—",
      "package": "—",
      "abi": [],
      "reason": "No verified execution report.",
      "date": "—",
      "reports": 0,
      "origin": "External",
      "iconSource": "No verified icon available"
    },
    {
      "id": "whatsapp",
      "name": "WhatsApp",
      "category": "Communication",
      "framework": "Unknown",
      "status": "Untested",
      "kind": "Not tested",
      "version": "—",
      "package": "—",
      "abi": [],
      "reason": "No verified execution report.",
      "date": "—",
      "reports": 0,
      "origin": "External",
      "iconSource": "No verified icon available"
    }
  ],
  "commits": [
    {
      "hash": "eb9590a5",
      "date": "2026-12-28",
      "subject": "docs(zephyr): fifteen apps compared in both engines (AET-225)"
    },
    {
      "hash": "9053ecb6",
      "date": "2026-12-28",
      "subject": "fix(window): a menu anchored past the edge moves inside, Wikipedia reads offline (0.23.70+228, AET-199)"
    },
    {
      "hash": "e69e0dd2",
      "date": "2026-12-28",
      "subject": "feat(linux): apps see every processor, Saber writes notes, large dialogs and early popups (0.23.69+227, AET-190, AET-199)"
    },
    {
      "hash": "4f13e0f7",
      "date": "2026-12-28",
      "subject": "feat(web): the app answers what its pages ask, AnkiDroid reviews cards (0.23.68+226, AET-226, AET-190)"
    },
    {
      "hash": "10bbd021",
      "date": "2026-12-28",
      "subject": "feat(window): a see-through screen shows the one below (0.23.67+225, AET-199)"
    },
    {
      "hash": "af865799",
      "date": "2026-12-28",
      "subject": "feat(install): a store opens the question of an installation, F-Droid works end to end (0.23.66+224, AET-205)"
    },
    {
      "hash": "e86499b4",
      "date": "2026-12-28",
      "subject": "feat(web): the page behind the app, search, and apps that measure the window (0.23.65+223, AET-226)"
    },
    {
      "hash": "6ea62d9d",
      "date": "2026-12-28",
      "subject": "feat(install): apps in several APKs, and updates that keep the data (0.23.64+222, AET-205)"
    }
  ],
  "graphics": {
    "batch": "20261216-153853-f5779874ca",
    "samples": [
      {
        "name": "Hello",
        "seconds": 14.147,
        "receipts": 1,
        "workers": 44
      },
      {
        "name": "Counter",
        "seconds": 12.415,
        "receipts": 95,
        "workers": 44
      },
      {
        "name": "Input",
        "seconds": 15.367,
        "receipts": 30,
        "workers": 44
      },
      {
        "name": "Keyboard",
        "seconds": 11.762,
        "receipts": 37,
        "workers": 44
      },
      {
        "name": "Layout",
        "seconds": 12.617,
        "receipts": 65,
        "workers": 44
      }
    ]
  },
  "hostOperations": [
    {
      "mode": "inode-cli",
      "median": 11.201,
      "p95": 23.416
    },
    {
      "mode": "inode-native",
      "median": 0.135,
      "p95": 0.344
    },
    {
      "mode": "ready-poll",
      "median": 32.872,
      "p95": 35.284
    },
    {
      "mode": "ready-kqueue",
      "median": 3.195,
      "p95": 3.386
    }
  ],
  "counterTrials": [
    {
      "source": "public-before-cache.jsonl",
      "variant": "before-cache",
      "batch": "fdcfac0884",
      "cached": 11,
      "system_count": 18,
      "scan_ms": 650,
      "first_ms": 15870.113,
      "drops": 1
    },
    {
      "source": "public-before-cache.jsonl",
      "variant": "before-cache",
      "batch": "e2a5e9170d",
      "cached": 11,
      "system_count": 18,
      "scan_ms": 650,
      "first_ms": 14994.097,
      "drops": 0
    },
    {
      "source": "public-directory-cache.jsonl",
      "variant": "directory-cache",
      "batch": "45d3787281",
      "cached": 15,
      "system_count": 18,
      "scan_ms": 463,
      "first_ms": 17749.892,
      "drops": 1
    },
    {
      "source": "public-apfs.jsonl",
      "variant": "apfs",
      "batch": "23e3e8277e",
      "cached": 16,
      "system_count": 18,
      "scan_ms": 238,
      "first_ms": 21284.785,
      "drops": 0
    },
    {
      "source": "public-renderer.jsonl",
      "variant": "renderer",
      "batch": "0059f6924e",
      "cached": 16,
      "system_count": 18,
      "scan_ms": 296,
      "first_ms": 25221.606,
      "drops": 6
    },
    {
      "source": "public-preflight.jsonl",
      "variant": "preflight",
      "batch": "365d1b02d0",
      "cached": 16,
      "system_count": 18,
      "scan_ms": 231,
      "first_ms": 17015.436,
      "drops": 1
    },
    {
      "source": "public-storage-dispatch.jsonl",
      "variant": "storage-dispatch",
      "batch": "2aaec0a8a3",
      "cached": 16,
      "system_count": 18,
      "scan_ms": 216,
      "first_ms": 14120.338,
      "drops": 1
    },
    {
      "source": "public-focus.jsonl",
      "variant": "focus",
      "batch": "c04d30c352",
      "cached": 16,
      "system_count": 18,
      "scan_ms": 225,
      "first_ms": 13926.652,
      "drops": 1
    }
  ],
  "cohorts": [
    {
      "id": "M07",
      "title": "Installation & local navigation",
      "goal": "Install a package, open Calculator, follow nested screens and return with the calculation intact. Edit and reopen a note in Notes. Track startup and gesture latency. Closing M07 also requires at least 14 distinct apps rated Perfect with aether run on QuickCore.",
      "tasks": [
        [
          "AET-172",
          "Local navigation and session lifecycle",
          "Completed",
          175,
          "172-navegacao-local.md"
        ],
        [
          "AET-045",
          "Expand the reference APK set",
          "Completed",
          48,
          "045-expansao-apks-proprios.md"
        ],
        [
          "AET-062",
          "Verify third-party APK admission",
          "Completed",
          65,
          "062-admissao-apks-terceiros.md"
        ],
        [
          "AET-070",
          "Verify real Android application flows",
          "Completed",
          73,
          "070-compatibilidade-apps-reais.md"
        ],
        [
          "AET-118",
          "Stabilize native Android application compatibility before Flutter",
          "Completed",
          121,
          "118-android-native-stabilization.md"
        ],
        [
          "AET-137",
          "Attribute Counter input latency across the presentation path",
          "Completed",
          142,
          "137-gestos.md"
        ],
        [
          "AET-142",
          "Reduce input and window resize latency",
          "Completed",
          147,
          "142-janelas.md"
        ],
        [
          "AET-072",
          "Specify the AET v1 container",
          "Completed",
          75,
          "072-especificacao-aet.md"
        ],
        [
          "AET-073",
          "Verify APK signatures and extract signer identity",
          "Completed",
          76,
          "073-assinatura-apk.md"
        ],
        [
          "AET-074",
          "Install, list and remove an owned APK in an AET container",
          "Completed",
          77,
          "074-instalacao-aet.md"
        ],
        [
          "AET-082",
          "Compose disposable, reusable and persistent environments",
          "Completed",
          85,
          "082-ambientes-de-execucao.md"
        ],
        [
          "AET-083",
          "Define authorization by usage mode",
          "Completed",
          86,
          "083-politica-de-modos.md"
        ],
        [
          "AET-076",
          "Run an installed application from its container",
          "Completed",
          79,
          "076-execucao-instalada.md"
        ],
        [
          "AET-163",
          "Expose installed application operations",
          "Completed",
          166,
          "163-contrato-instalacoes.md"
        ],
        [
          "AET-078",
          "Run an AET container by double-clicking",
          "Completed",
          81,
          "078-abertura-aet.md"
        ],
        [
          "AET-079",
          "Generate an optional macOS app launcher",
          "Completed",
          82,
          "079-launcher-macos.md"
        ],
        [
          "AET-050",
          "Run the first owned Flutter APK in release mode",
          "Completed",
          53,
          "050-flutter-apk-release.md"
        ],
        [
          "AET-043",
          "Measure startup, memory, CPU, IPC and frames",
          "Completed",
          46,
          "043-bench-sessao.md"
        ],
        [
          "AET-133",
          "Trace installed Counter gestures through presentation and recovery",
          "Completed",
          138,
          "133-correlacao-counter.md"
        ],
        [
          "AET-135",
          "Remove the auxiliary ART instance from application launch",
          "Completed",
          140,
          "135-cliente.md"
        ],
        [
          "AET-148",
          "Migrate session ownership to Rust",
          "Completed",
          153,
          "148-sessao-rust.md"
        ],
        [
          "AET-149",
          "Confine the hosted Android worker",
          "Completed",
          154,
          "149-confinamento-hospedado.md"
        ],
        [
          "AET-171",
          "Reopen installations across host volume renumbering",
          "Completed",
          174,
          "171-volume-apos-reinicio.md"
        ],
        [
          "AET-182",
          "Manage Android app permissions in Aether Settings",
          "Completed",
          185,
          "182-configuracoes-android.md"
        ],
        [
          "AET-183",
          "Run release Flutter apps on QuickCore",
          "Completed",
          186,
          "183-apps-flutter.md"
        ],
        [
          "AET-185",
          "Show Android app notifications on the Mac",
          "Completed",
          188,
          "185-notificacoes-macos.md"
        ],
        [
          "AET-186",
          "Separate essential inputs from test results",
          "Completed",
          189,
          "186-pasta-essentials.md"
        ],
        [
          "AET-188",
          "Share one storage folder between Android apps",
          "Completed",
          191,
          "188-armazenamento-compartilhado.md"
        ],
        [
          "AET-189",
          "Keep file descriptors out of the wrong process",
          "Completed",
          192,
          "189-descritores-herdados.md"
        ],
        [
          "AET-190",
          "Answer the system services common apps ask for",
          "Completed",
          193,
          "190-servicos-pedidos-por-apps.md"
        ],
        [
          "AET-191",
          "Answer what an app asks about its own package",
          "Completed",
          194,
          "191-informacoes-do-proprio-pacote.md"
        ],
        [
          "AET-192",
          "Bring back a screen that is already in the task",
          "Completed",
          195,
          "192-reabrir-telas-da-tarefa.md"
        ],
        [
          "AET-193",
          "Provide shared media to Android apps",
          "Completed",
          196,
          "193-provedor-de-midia.md"
        ],
        [
          "AET-194",
          "Use the original Android renderer in every window",
          "Completed",
          197,
          "194-renderizador-original.md"
        ]
      ],
      "candidates": [
        {
          "name": "Fossify Calculator Beta",
          "package": "org.fossify.math",
          "version": "1.4.0 (10)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "CalcYou",
          "package": "net.youapps.calcyou",
          "version": "5.3 (11)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Calculator++",
          "package": "org.solovyev.android.calculator",
          "version": "2.3.3 (161)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Unitto — calculator and unit converter",
          "package": "com.sadellie.unitto",
          "version": "Titanium yellow (76)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Converter NOW: Unit Converter",
          "package": "com.ferrarid.converterpro",
          "version": "4.7.0 (56)",
          "abi": "ARM64",
          "flutter": true
        },
        {
          "name": "Fossify Notes Beta",
          "package": "org.fossify.notes",
          "version": "1.7.0 (13)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Fossify Clock Beta",
          "package": "org.fossify.clock",
          "version": "1.6.0 (10)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Clock You",
          "package": "com.bnyro.clock",
          "version": "13.0 (26)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Currencies: Exchange Rate Calculator",
          "package": "de.salomax.currencies",
          "version": "1.23.0 (12300)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Flutter McSweepy",
          "package": "de.justquitstudios.fluttermcsweepy",
          "version": "1.1.0 (4)",
          "abi": "ARM64",
          "flutter": true
        }
      ]
    },
    {
      "id": "M08",
      "title": "Audio & playback",
      "goal": "Play, pause, seek and recover audio focus. Interrupt speech synthesis. Confirm that playback stops and resources are released.",
      "tasks": [
        [
          "AET-173",
          "Audio playback and focus",
          "Planned",
          176,
          "173-reproducao-audio.md"
        ],
        [
          "AET-203",
          "Run SystemServer sessions and test campaigns without Python",
          "Planned",
          null,
          "203-sessao-sem-python.md"
        ],
        [
          "AET-056",
          "Evaluate audio and on-demand device access",
          "Conditional",
          59,
          "056-audio-dispositivos.md"
        ],
        [
          "AET-153",
          "Diagnose MediaPlayer startup in SystemServer",
          "Investigating",
          158,
          "153-mediaplayer-system-server.md"
        ],
        [
          "AET-136",
          "Acquire isolated workers only for active consumers",
          "In progress",
          141,
          "136-workers.md"
        ],
        [
          "AET-143",
          "Control frame queues, synchronization and idle work",
          "In progress",
          148,
          "143-quadros.md"
        ],
        [
          "AET-140",
          "Extract services and capabilities from SystemServer",
          "In progress",
          145,
          "140-servicos.md"
        ],
        [
          "AET-196",
          "Verify APK signatures in Rust",
          "Planned",
          199,
          "196-assinatura-em-rust.md"
        ],
        [
          "AET-152",
          "Measure click and typing latency",
          "Deferred",
          157,
          "152-latencia-de-interacao.md"
        ],
        [
          "AET-154",
          "Maintain a progressive compatibility catalogue",
          "In progress",
          159,
          "154-catalogo-de-compatibilidade.md"
        ]
      ],
      "candidates": [
        {
          "name": "Fossify Music Player",
          "package": "org.fossify.musicplayer",
          "version": "1.8.6 (19)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Vanilla Music",
          "package": "ch.blinkenlights.android.vanilla",
          "version": "1.3.2 (13200)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Auxio",
          "package": "org.oxycblt.auxio",
          "version": "4.1.5 (75)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Booming Music",
          "package": "com.mardous.booming",
          "version": "1.4.2 (1420300)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "TTS Util",
          "package": "com.danefinlay.ttsutil",
          "version": "4.1.1 (10)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Vinyl Music Player",
          "package": "com.poupa.vinylmusicplayer",
          "version": "1.11.0 (202)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Fossify Voice Recorder Beta",
          "package": "org.fossify.voicerecorder",
          "version": "1.7.5 (22)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Timidity AE",
          "package": "com.xperia64.timidityae",
          "version": "3.0.6 (96)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Transistor - Simple Radio App",
          "package": "org.y20k.transistor",
          "version": "4.3.11 (118)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "AntennaPod - Podcast Player",
          "package": "de.danoeh.antennapod",
          "version": "3.13.0 (3130095)",
          "abi": "ARM64",
          "flutter": false
        }
      ]
    },
    {
      "id": "M09",
      "title": "Files & documents",
      "goal": "Open, edit and reopen documents. Inspect test intents and revoke URI access during a read.",
      "tasks": [
        [
          "AET-174",
          "Document providers and URI grants",
          "Planned",
          177,
          "174-documentos-grants.md"
        ],
        [
          "AET-198",
          "Show Mac folders inside the shared app storage",
          "Planned",
          201,
          "198-pastas-do-mac.md"
        ],
        [
          "AET-075",
          "Update an installed application atomically",
          "Planned",
          78,
          "075-atualizacao-aet.md"
        ],
        [
          "AET-077",
          "Associate APK and AET files on macOS and confirm installs",
          "In progress",
          80,
          "077-tipos-e-instalador-macos.md"
        ],
        [
          "AET-080",
          "Export and import AET containers",
          "Planned",
          83,
          "080-exportacao-importacao-aet.md"
        ],
        [
          "AET-141",
          "Eliminate redundant lookups and loading",
          "In progress",
          146,
          "141-reuso.md"
        ],
        [
          "AET-071",
          "Reuse APK analysis between inventory and extraction",
          "Planned",
          74,
          "071-reuso-analise-apk.md"
        ],
        [
          "AET-138",
          "Grant and revoke private SQLite WAL mappings",
          "In progress",
          143,
          "138-wal.md"
        ],
        [
          "AET-139",
          "Verify protected storage readiness and Keystore authorization",
          "In progress",
          144,
          "139-chaves.md"
        ],
        [
          "AET-195",
          "Write to public folders without all-files access",
          "Planned",
          198,
          "195-gravar-em-pastas-publicas.md"
        ]
      ],
      "candidates": [
        {
          "name": "Fossify File Manager",
          "package": "org.fossify.filemanager",
          "version": "1.6.5 (17)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Amaze File Manager",
          "package": "com.amaze.filemanager",
          "version": "3.11.5 (127)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Material Files",
          "package": "me.zhanghai.android.files",
          "version": "1.7.5 (40)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Fossify Documents Beta",
          "package": "org.fossify.documents",
          "version": "1.2.2 (30)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "DiskUsage",
          "package": "com.google.android.diskusage",
          "version": "5.0-alpha1 (5001)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "MJ PDF",
          "package": "com.gitlab.mudlej.MjPdfReader",
          "version": "3.2.3 (6202)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "MuPDF viewer",
          "package": "com.artifex.mupdf.viewer.app",
          "version": "1.28.5a (270)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "KOReader",
          "package": "org.koreader.launcher.fdroid",
          "version": "v2026.07.1 (119462)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Librera Reader",
          "package": "com.foobnix.pro.pdf.reader",
          "version": "10.3.0-fdroid (7907)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Intent Intercept",
          "package": "de.k3b.android.intentintercept",
          "version": "4.1.0 (408)",
          "abi": "Unspecified",
          "flutter": false
        }
      ]
    },
    {
      "id": "M10",
      "title": "Editing & productivity",
      "goal": "Preserve selections, edits and local state across restarts. Test keyboard and autofill providers with synthetic data.",
      "tasks": [
        [
          "AET-175",
          "Local editing and clipboard",
          "Planned",
          178,
          "175-edicao-local.md"
        ],
        [
          "AET-044",
          "Evaluate on-demand activation and caching",
          "Conditional",
          47,
          "044-ativacao-e-cache.md"
        ],
        [
          "AET-155",
          "Measure continuous interaction latency",
          "Deferred",
          160,
          "155-latencia-continua.md"
        ],
        [
          "AET-046",
          "Expose session logs, reset and state in the CLI",
          "Planned",
          49,
          "046-logs-reset-e-estados.md"
        ],
        [
          "AET-160",
          "Share the administrative model across interfaces",
          "In progress",
          163,
          "160-modelo-administrativo.md"
        ],
        [
          "AET-161",
          "Create Aether Studio",
          "In progress",
          164,
          "161-aether-studio.md"
        ],
        [
          "AET-162",
          "Evolve the terminal dashboard",
          "In progress",
          165,
          "162-evolucao-tui.md"
        ],
        [
          "AET-164",
          "Expose session operations",
          "Planned",
          167,
          "164-contrato-sessoes.md"
        ],
        [
          "AET-132",
          "Separate public app launches from the test harness and measure each phase",
          "In progress",
          137,
          "132-caminho-run.md"
        ],
        [
          "AET-134",
          "Decouple application readiness from global Android boot",
          "In progress",
          139,
          "134-prontidao.md"
        ]
      ],
      "candidates": [
        {
          "name": "AnySoftKeyboard",
          "package": "com.menny.android.anysoftkeyboard",
          "version": "1.13.8175 (8175)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Fossify Calendar",
          "package": "org.fossify.calendar",
          "version": "1.12.2 (25)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Fossify Contacts",
          "package": "org.fossify.contacts",
          "version": "1.6.0 (13)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Markor",
          "package": "net.gsantner.markor",
          "version": "2026.10.0 (164)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "KeePassDX Passkey Vault",
          "package": "com.kunzisoft.keepass.libre",
          "version": "4.6.2 (46200)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Tasks.org: Open-source To-Do Lists & Reminders",
          "package": "org.tasks",
          "version": "15.14.2 (151414)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Loop Habit Tracker",
          "package": "org.isoron.uhabits",
          "version": "2.3.2 (20302)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "AnkiDroid: Flashcards",
          "package": "com.ichi2.anki",
          "version": "2.25.3 (225033003)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Saber",
          "package": "com.adilhanney.saber",
          "version": "1.37.1 (1370102)",
          "abi": "ARM64",
          "flutter": true
        },
        {
          "name": "Xournal++",
          "package": "online.xournal.mobile",
          "version": "1.1.11 (27)",
          "abi": "ARM64",
          "flutter": true
        }
      ]
    },
    {
      "id": "M11",
      "title": "Connectivity & catalogues",
      "goal": "Browse a catalogue, discover a local peer, cancel transfers and handle network loss without leaking data between sessions.",
      "tasks": [
        [
          "AET-176",
          "Network and catalogue operations",
          "Planned",
          179,
          "176-catalogos-rede.md"
        ],
        [
          "AET-144",
          "Separate shared infrastructure from private app state",
          "Investigating",
          149,
          "144-compartilhamento.md"
        ],
        [
          "AET-165",
          "Inspect capability gates",
          "Planned",
          168,
          "165-contrato-gates.md"
        ],
        [
          "AET-147",
          "Connect milestone evidence to the dashboard and CLI",
          "In progress",
          152,
          "147-painel.md"
        ],
        [
          "AET-150",
          "Reduce Linux compatibility costs in ART",
          "In progress",
          155,
          "150-camada-linux.md"
        ],
        [
          "AET-151",
          "Evaluate classpath prefetching",
          "Closed without improvement",
          156,
          "151-leitura-antecipada-classpath.md"
        ]
      ],
      "candidates": [
        {
          "name": "F-Droid",
          "package": "org.fdroid.fdroid",
          "version": "2.1.0-alpha1 (2001001)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "F-Droid Nearby",
          "package": "org.fdroid.nearby",
          "version": "0.1 (2)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Droid-ify",
          "package": "com.looker.droidify",
          "version": "0.7.8 (780)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Feeder",
          "package": "com.nononsenseapps.feeder",
          "version": "2.25.0 (4191)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Read You",
          "package": "me.ash.reader",
          "version": "0.16.2 (47)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Translate You",
          "package": "com.bnyro.translate",
          "version": "20.0 (57)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "LocalSend",
          "package": "org.localsend.localsend_app",
          "version": "1.19.1 (663)",
          "abi": "ARM64",
          "flutter": true
        },
        {
          "name": "KDE Connect",
          "package": "org.kde.kdeconnect_tp",
          "version": "1.37.6 (13706)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Syncthing-Fork",
          "package": "com.github.catfriend1.syncthingfork",
          "version": "2.2.0.2 (2020002)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "DAVx⁵",
          "package": "at.bitfire.davdroid",
          "version": "4.5.23-ose (405230001)",
          "abi": "ARM64",
          "flutter": false
        }
      ]
    },
    {
      "id": "M12",
      "title": "Graphics, video & Flutter",
      "goal": "Present a Flutter release build, compare frame pacing and verify video playback during resize. Revoke test surface capture.",
      "tasks": [
        [
          "AET-177",
          "Graphics and video presentation",
          "Planned",
          180,
          "177-graficos-video.md"
        ],
        [
          "AET-145",
          "Compare graphics buffer transport and presentation paths",
          "Investigating",
          150,
          "145-transporte.md"
        ],
        [
          "AET-146",
          "Measure scaling, responsiveness and memory pressure",
          "Investigating",
          151,
          "146-escala.md"
        ],
        [
          "AET-166",
          "Run benchmark series from the CLI",
          "In progress",
          169,
          "166-contrato-benchmarks.md"
        ],
        [
          "AET-119",
          "Establish native window authority in Rust",
          "In progress",
          124,
          "119-substituicao-seletiva-componentes.md"
        ],
        [
          "AET-170",
          "Configure compatibility per session",
          "In progress",
          173,
          "170-configuracao-de-compatibilidade.md"
        ]
      ],
      "candidates": [
        {
          "name": "VLC",
          "package": "org.videolan.vlc",
          "version": "3.7.2 (13070206)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "mpv-android",
          "package": "is.xyz.mpv",
          "version": "2026-09-17-release (48)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Fossify Gallery",
          "package": "org.fossify.gallery",
          "version": "1.14.3 (50)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Fossify Paint Beta",
          "package": "org.fossify.paint",
          "version": "1.4.0 (7)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Screenshot Tile (NoRoot)",
          "package": "com.github.cvzi.screenshottile",
          "version": "2.21.4 (150)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Aves Libre",
          "package": "deckers.thibault.aves.libre",
          "version": "1.15.14 (18802)",
          "abi": "ARM64",
          "flutter": true
        },
        {
          "name": "Unciv",
          "package": "com.unciv.app",
          "version": "5.0.7 (1292)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "SuperTuxKart",
          "package": "org.supertuxkart.stk",
          "version": "1.4 (312)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Mindustry",
          "package": "io.anuke.mindustry",
          "version": "8-fdroid-160.8 (1116)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Shattered Pixel Dungeon",
          "package": "com.shatteredpixel.shatteredpixeldungeon",
          "version": "4.0.3 (932)",
          "abi": "ARM64",
          "flutter": false
        }
      ]
    },
    {
      "id": "M13",
      "title": "Capture & sensors",
      "goal": "Grant, deny and revoke access to cameras, microphones, sensors and simulated BLE peripherals. Verify that observers stop.",
      "tasks": [
        [
          "AET-178",
          "Capture and sensor permissions",
          "Planned",
          181,
          "178-captura-sensores.md"
        ],
        [
          "AET-084",
          "Inventory ADB and commands used by flutter run",
          "Planned",
          87,
          "084-inventario-adb-flutter.md"
        ],
        [
          "AET-047",
          "Verify ADB discovery and authorization",
          "Conditional",
          50,
          "047-descoberta-adb.md"
        ],
        [
          "AET-085",
          "Support shell commands required by developer tools",
          "Conditional",
          88,
          "085-comandos-de-shell.md"
        ],
        [
          "AET-048",
          "Install and launch the fixture via ADB",
          "Conditional",
          51,
          "048-instalacao-adb.md"
        ],
        [
          "AET-049",
          "Verify Logcat and authorized forwarding",
          "Conditional",
          52,
          "049-logcat-e-portas.md"
        ],
        [
          "AET-156",
          "Unify framework JNI ownership per process",
          "In progress",
          161,
          "156-binder-jni-canonico.md"
        ]
      ],
      "candidates": [
        {
          "name": "Open Camera",
          "package": "net.sourceforge.opencamera",
          "version": "1.57 (97)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Fossify Camera Beta",
          "package": "org.fossify.camera",
          "version": "1.5.0 (11)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Barcode Scanner",
          "package": "com.atharok.barcodescanner",
          "version": "1.27.0 (53)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "QR Scanner (PFA)",
          "package": "com.secuso.privacyFriendlyCodeScanner",
          "version": "4.6.19 (102)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "OpenCamera Sensors",
          "package": "com.opencamera_sensors.app",
          "version": "1.48.3.1 (81)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "phyphox",
          "package": "de.rwth_aachen.phyphox",
          "version": "1.3.0 (1030003)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Compass",
          "package": "com.bobek.compass",
          "version": "2.3.1 (38)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Gadgetbridge",
          "package": "nodomain.freeyourgadget.gadgetbridge",
          "version": "2026.11.1 (257)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Sensor Spot",
          "package": "com.github.umercodez.sensorspot",
          "version": "1.16.0 (28)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Tuner",
          "package": "org.billthefarmer.tuner",
          "version": "1.58 (158)",
          "abi": "Unspecified",
          "flutter": false
        }
      ]
    },
    {
      "id": "M14",
      "title": "Maps & location",
      "goal": "Follow synthetic routes with location available, unavailable and revoked. Check GNSS callbacks and measure update costs.",
      "tasks": [
        [
          "AET-179",
          "Location and map sessions",
          "Planned",
          182,
          "179-localizacao-mapas.md"
        ],
        [
          "AET-086",
          "Reuse validation and extraction across deployments",
          "Conditional",
          89,
          "086-deploy-incremental.md"
        ],
        [
          "AET-051",
          "Verify Flutter Tools, hot reload and DevTools",
          "Conditional",
          54,
          "051-flutter-debug.md"
        ],
        [
          "AET-087",
          "Verify Flutter workflows in VS Code and Android Studio",
          "Conditional",
          90,
          "087-ides.md"
        ],
        [
          "AET-157",
          "Verify Rust architecture and QGK boundaries",
          "In progress",
          162,
          "157-qualidade-arquitetural.md"
        ]
      ],
      "candidates": [
        {
          "name": "Organic Maps・Offline Map & GPS",
          "package": "app.organicmaps",
          "version": "2026.12.02-5-FDroid (26120205)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "OsmAnd~",
          "package": "net.osmand.plus",
          "version": "5.5.4 (550403)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "StreetComplete",
          "package": "de.westnordost.streetcomplete",
          "version": "65.1 (6501)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Vespucci - an OSM Editor",
          "package": "de.blau.android",
          "version": "22.2.0.0 (3601)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "OpenTracks (Non-reproducible)",
          "package": "de.dennisguse.opentracks",
          "version": "v4.29.1irreproducible (6792)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "OwnTracks",
          "package": "org.owntracks.android",
          "version": "2.6.0 (420600069)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "RunnerUp",
          "package": "org.runnerup.free",
          "version": "2.11.0.1 (23000372)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Trackbook - Movement Recorder",
          "package": "org.y20k.trackbook",
          "version": "2.5.2 (62)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "GPS Cockpit",
          "package": "org.woheller69.gpscockpit",
          "version": "3.0 (300)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Offi",
          "package": "de.schildbach.oeffi",
          "version": "14.0.12 (140012)",
          "abi": "Unspecified",
          "flutter": false
        }
      ]
    },
    {
      "id": "M15",
      "title": "Communication & background work",
      "goal": "Check notifications, cancellation and recovery after suspension. Exercise simulated calls and measure idle memory and energy.",
      "tasks": [
        [
          "AET-180",
          "Background work and notifications",
          "Planned",
          183,
          "180-segundo-plano.md"
        ],
        [
          "AET-054",
          "Verify device profiles and headless automation",
          "Conditional",
          57,
          "054-perfis-e-automacao.md"
        ],
        [
          "AET-089",
          "Run Flutter and Aether tests in CI",
          "Conditional",
          92,
          "089-testes-flutter-e-ci.md"
        ],
        [
          "AET-088",
          "Measure the development cycle against Android Emulator",
          "Conditional",
          91,
          "088-bench-ciclo-dev.md"
        ],
        [
          "AET-125",
          "Apply QGK to environments, services and resources",
          "In progress",
          130,
          "125-qgk-servicos-sob-demanda.md"
        ],
        [
          "AET-168",
          "Audit SystemServer responsibilities",
          "Investigating",
          171,
          "168-auditoria-servicos-system-server.md"
        ]
      ],
      "candidates": [
        {
          "name": "Telegram X FOSS",
          "package": "org.thunderdog.challegram",
          "version": "0.28.11.1800 (1800202)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "SimpleX Chat",
          "package": "chat.simplex.app",
          "version": "7.1.9 (408)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "K-9 Mail",
          "package": "com.fsck.k9",
          "version": "26.1 (39049)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Fossify Phone",
          "package": "org.fossify.phone",
          "version": "1.11.1 (22)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "FairEmail",
          "package": "eu.faircode.email",
          "version": "1.2344 (2344)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Cheogram",
          "package": "com.cheogram.android",
          "version": "2.19.4-1+free (4206604)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Conversations",
          "package": "eu.siacs.conversations",
          "version": "2.21.5+free (4218804)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Element Classic",
          "package": "im.vector.app",
          "version": "1.6.62 (40106622)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "FluffyChat Matrix Messenger",
          "package": "chat.fluffy.fluffychat",
          "version": "2.11.6 (3580)",
          "abi": "ARM64",
          "flutter": true
        },
        {
          "name": "Fossify Messages",
          "package": "org.fossify.messages",
          "version": "1.10.3 (27)",
          "abi": "ARM64",
          "flutter": false
        }
      ]
    },
    {
      "id": "M16",
      "title": "Web & final integration",
      "goal": "Distinguish external links, custom tabs and embedded content with a dedicated WebView diagnostic. Replay earlier workflows across all three regimes, the CLI and Studio.",
      "tasks": [
        [
          "AET-181",
          "Web integration and cross-regime validation",
          "Planned",
          184,
          "181-web-integracao.md"
        ],
        [
          "AET-167",
          "Distribute Aether Studio",
          "Planned",
          170,
          "167-distribuicao-studio.md"
        ],
        [
          "AET-129",
          "Evaluate further selective replacements",
          "Conditional",
          134,
          "129-substituicoes-apos-m06.md"
        ],
        [
          "AET-116",
          "Coordinate measured optimizations in existing work",
          "In progress",
          119,
          "116-coordenacao-otimizacoes.md"
        ],
        [
          "AET-130",
          "Consolidate QGK across Core and M00–M06",
          "In progress",
          135,
          "130-consolidacao-qgk.md"
        ],
        [
          "AET-169",
          "Make QuickCore the hosted runtime authority",
          "In progress",
          172,
          "169-quickcore-autoridade.md"
        ]
      ],
      "candidates": [
        {
          "name": "Fennec F-Droid",
          "package": "org.mozilla.fennec_fdroid",
          "version": "162.0.0 (1620020)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "DuckDuckGo Privacy Browser",
          "package": "com.duckduckgo.mobile.android",
          "version": "5.306.0 (53060000)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "CanIWebView",
          "package": "com.caniwebview.android",
          "version": "1.1.0 (1100)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Privacy Browser",
          "package": "com.stoutner.privacybrowser.standard",
          "version": "3.20.1 (81)",
          "abi": "Unspecified",
          "flutter": false
        },
        {
          "name": "Wikipedia",
          "package": "org.wikipedia",
          "version": "r/50625-r-2026-12-14 (50625)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Nextcloud",
          "package": "com.nextcloud.client",
          "version": "35.1.1 (350010190)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "NewPipe",
          "package": "org.schabi.newpipe",
          "version": "0.29.3 (1017)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Jellyfin",
          "package": "org.jellyfin.mobile",
          "version": "2.7.3 (2070399)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Tusky",
          "package": "com.keylesspalace.tusky",
          "version": "33.1 (145)",
          "abi": "ARM64",
          "flutter": false
        },
        {
          "name": "Joplin",
          "package": "net.cozic.joplin",
          "version": "3.7.14 (2097823)",
          "abi": "ARM64",
          "flutter": false
        }
      ]
    }
  ],
  "googleTasks": [
    [
      "AET-187",
      "Plan compatibility with the Google ecosystem",
      "In progress",
      190,
      "187-ecossistema-google.md"
    ],
    [
      "AET-200",
      "Let apps use services and providers of other installed apps",
      "In progress",
      null,
      "200-servicos-entre-apps.md"
    ],
    [
      "AET-204",
      "Give apps their network connections",
      "In progress",
      null,
      "204-rede-dos-apps.md"
    ],
    [
      "AET-201",
      "Support Android accounts from an installed authenticator",
      "In progress",
      null,
      "201-contas-locais.md"
    ],
    [
      "AET-202",
      "Run a quick battery with our own test apps",
      "Planned",
      null,
      "202-bateria-rapida.md"
    ],
    [
      "AET-199",
      "Keep Fossify Notes open when its menu opens in full screen",
      "In progress",
      202,
      "199-menu-em-tela-cheia.md"
    ],
    [
      "AET-205",
      "Support installation by third-party apps",
      "In progress",
      null,
      "205-instalacao-por-terceiros.md"
    ],
    [
      "AET-061",
      "Investigate a real 4 KiB-only ELF",
      "Conditional",
      64,
      "061-compatibilidade-4k.md"
    ],
    [
      "AET-225",
      "Zephyr 0.1: first version used alongside M07.5",
      "In progress",
      null,
      "225-zephyr-0-1.md"
    ],
    [
      "AET-227",
      "GApps: read and inventory distributions",
      "In progress",
      null,
      "227-gapps-leitura.md"
    ],
    [
      "AET-228",
      "GApps: find the original of a repackaged APK",
      "Planned",
      null,
      "228-gapps-originais.md"
    ],
    [
      "AET-229",
      "GApps: install, update and roll back as a group",
      "Planned",
      null,
      "229-gapps-transacao.md"
    ],
    [
      "AET-230",
      "GApps: system components without privileges",
      "Planned",
      null,
      "230-gapps-contratos-de-sistema.md"
    ],
    [
      "AET-231",
      "Original Play services as an unprivileged provider",
      "Planned",
      null,
      "231-play-services-originais.md"
    ],
    [
      "AET-232",
      "GApps in the CLI and Aether Settings",
      "Planned",
      null,
      "232-gapps-interface.md"
    ],
    [
      "AET-233",
      "GApps: MindTheGapps, NikGapps and BiTGApps",
      "Planned",
      null,
      "233-gapps-outras-distribuicoes.md"
    ],
    [
      "AET-234",
      "On-demand provider: the right process, one verification",
      "In progress",
      null,
      "234-provedor-sob-demanda.md"
    ],
    [
      "AET-235",
      "Generic sharedUserId and signature rotation",
      "In progress",
      null,
      "235-identidade-compartilhada.md"
    ],
    [
      "AET-236",
      "4 KiB libraries in apps that do not extract them",
      "In progress",
      null,
      "236-bibliotecas-4k-sem-extracao.md"
    ]
  ],
  "googleTargets": [
    {
      "package": "com.google.android.calculator",
      "name": "Google Calculator",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.deskclock",
      "name": "Google Clock",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.calendar",
      "name": "Google Calendar",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.contacts",
      "name": "Google Contacts",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.keep",
      "name": "Google Keep - Notes and lists",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.nbu.files",
      "name": "Files by Google",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.tasks",
      "name": "Google Tasks",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.translate",
      "name": "Google Translate",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.authenticator2",
      "name": "Google Authenticator",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.inputmethod.latin",
      "name": "Gboard - the Google Keyboard",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.gm",
      "name": "Gmail",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.docs",
      "name": "Google Drive",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.docs.editors.docs",
      "name": "Google Docs",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.docs.editors.sheets",
      "name": "Google Sheets",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.docs.editors.slides",
      "name": "Google Slides",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.photos",
      "name": "Google Photos",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.subscriptions.red",
      "name": "Google One",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.classroom",
      "name": "Google Classroom",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.dynamite",
      "name": "Google Chat",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.magazines",
      "name": "Google News - Daily Headlines",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.youtube",
      "name": "YouTube",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.youtube.music",
      "name": "YouTube Music",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.youtube.creator",
      "name": "YouTube Studio",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.youtube.kids",
      "name": "YouTube Kids",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.videos",
      "name": "Google TV",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.books",
      "name": "Google Play Books & Audiobooks",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.cultural",
      "name": "Google Arts & Culture",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.maps",
      "name": "Google Maps",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.mapslite",
      "name": "Google Maps Go",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.earth",
      "name": "Google Earth",
      "type": "Google ecosystem"
    },
    {
      "package": "com.waze",
      "name": "Waze Navigation & Live Traffic",
      "type": "Google ecosystem"
    },
    {
      "package": "com.android.chrome",
      "name": "Google Chrome",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.googlequicksearchbox",
      "name": "Google",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.bard",
      "name": "Google Gemini",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.ar.lens",
      "name": "Google Lens",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.googleassistant",
      "name": "Google Assistant",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.labs.language.tailwind",
      "name": "Gemini Notebook",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.tachyon",
      "name": "Google Meet",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.messaging",
      "name": "Google Messages",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.dialer",
      "name": "Phone by Google",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.chromecast.app",
      "name": "Google Home",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.adm",
      "name": "Google’s Find Hub",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.apps.fitness",
      "name": "Google Fit: Activity Tracking",
      "type": "Google ecosystem"
    },
    {
      "package": "com.fitbit.FitbitMobile",
      "name": "Google Health (Fitbit)",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.projection.gearhead",
      "name": "Android Auto",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.gms",
      "name": "Google Play services",
      "type": "Component"
    },
    {
      "package": "com.android.vending",
      "name": "Google Play Store",
      "type": "Component"
    },
    {
      "package": "com.google.android.gsf",
      "name": "Google Services Framework",
      "type": "Component"
    },
    {
      "package": "com.google.android.play.games",
      "name": "Google Play Games",
      "type": "Google ecosystem"
    },
    {
      "package": "com.google.android.webview",
      "name": "Android System WebView",
      "type": "Component"
    },
    {
      "name": "VLC",
      "package": "org.videolan.vlc",
      "type": "Third-party app"
    },
    {
      "name": "Material Files",
      "package": "me.zhanghai.android.files",
      "type": "Third-party app"
    },
    {
      "name": "AntennaPod",
      "package": "de.danoeh.antennapod",
      "type": "Third-party app"
    },
    {
      "name": "NewPipe",
      "package": "org.schabi.newpipe",
      "type": "Third-party app"
    },
    {
      "name": "AnkiDroid",
      "package": "com.ichi2.anki",
      "type": "Third-party app"
    },
    {
      "name": "Thunderbird",
      "package": "net.thunderbird.android",
      "type": "Third-party app"
    },
    {
      "name": "Saber",
      "package": "com.adilhanney.saber",
      "type": "Third-party app"
    },
    {
      "name": "Wikipedia",
      "package": "org.wikipedia",
      "type": "Third-party app"
    },
    {
      "name": "F-Droid",
      "package": "org.fdroid.fdroid",
      "type": "Third-party app"
    },
    {
      "name": "Signal",
      "package": "org.thoughtcrime.securesms",
      "type": "Third-party app"
    }
  ]
};
