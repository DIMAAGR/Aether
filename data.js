window.AETHER_DATA = {
  "snapshot": "2026-12-16",
  "revision": "8366388eeceb66a726242b5a47468fa72b2f0c40",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "assets/app-icons/Messaging.png",
      "iconSource": "Original AOSP APK launcher resource"
    },
    {
      "id": "com.darkempire78.opencalculator",
      "name": "OpenCalc",
      "category": "Utilities",
      "framework": "Android",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/com.darkempire78.opencalculator/en-US/icon_dbIkMwJcZPVKJE9anaEnXM4UfhracHYNVoP3aqMP54Q%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/com.darkempire78.opencalculator/",
      "iconSha256": "75b22433025c64f54a244f5a9da1275cce147e1ada70760d5683f76aa30fe784"
    },
    {
      "id": "org.fossify.notes",
      "name": "Fossify Notes",
      "category": "Productivity",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.notes/en-US/icon_kEEs7KNI8HGTavwTVK1l2bC02mkgB5LAdWTi54Z6Psc%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.notes/",
      "iconSha256": "90412ceca348f071936afc1354ad65d9b0b4da69200792c07564e2e7867a3ec7"
    },
    {
      "id": "org.fossify.clock",
      "name": "Fossify Clock",
      "category": "Utilities",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.clock/en-US/icon_I2dYnnRKTH1elfKmd3Ukz-xmCT0kbq2RCMU-ttaQvrg%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.clock/",
      "iconSha256": "2367589e744a4c7d5e95f2a6777524cfec66093d246ead9108c53eb6d690beb8"
    },
    {
      "id": "net.gsantner.markor",
      "name": "Markor",
      "category": "Productivity",
      "framework": "Android",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/net.gsantner.markor/en-US/icon_jm7Yt2QTE4iuxQp_T98o-PSJ4m6GPzmawSrx99KYiE8%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/net.gsantner.markor/",
      "iconSha256": "8e6ed8b764131388aec50a7f4fdf28f8f489e26e863f399ac12af1f7d298884f"
    },
    {
      "id": "org.fossify.calendar",
      "name": "Fossify Calendar",
      "category": "Productivity",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.calendar/en-US/icon_BAhUc7CcTB0Q-Lko-Vlp3ywXIZoeMf7r2gkDB8fIyRM%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.calendar/",
      "iconSha256": "04085473b09c4c1d10f8b928f95969df2c17219a1e31feebda090307c7c8c913"
    },
    {
      "id": "me.zhanghai.android.files",
      "name": "Material Files",
      "category": "Files",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "sha256": "2fe900bf43d725b655008d438f5ca46d0da0f301e3784403b5b96c3fc2df6e8a",
      "origin": "F-Droid",
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/me.zhanghai.android.files/en-US/icon_BFY8kIAZkrB0kKwXt1uVDgghMociormUlcOIedEh2mA%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/me.zhanghai.android.files/",
      "iconSha256": "04563c90801992b07490ac17b75b950e0821328722a2b99495c38879d121da60"
    },
    {
      "id": "org.fossify.filemanager",
      "name": "Fossify File Manager",
      "category": "Files",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.filemanager/en-US/icon_IjcgJgPCk3zYIJ99OnzDV7ERXk0Ghdq5aBNEeeZwrEU%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.filemanager/",
      "iconSha256": "2237202603c2937cd8209f7d3a7cc357b1115e4d0685dab968134479e670ac45"
    },
    {
      "id": "org.fossify.gallery",
      "name": "Fossify Gallery",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.gallery/en-US/icon_PacTnoui8YxLsg0xPUkfzomGKFZemSHSr4p2qqrTn1Q%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.gallery/",
      "iconSha256": "3da7139e8ba2f18c4bb20d313d491fce898628565e9921d2af8a76aaaad39f54"
    },
    {
      "id": "org.fossify.contacts",
      "name": "Fossify Contacts",
      "category": "Productivity",
      "framework": "Android / Native",
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.fossify.contacts/en-US/icon_KiGiEsSyQLlycwpDjVYUn0jCqGWzHURP4iJQwrFVLGM%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.fossify.contacts/",
      "iconSha256": "2a21a212c4b240b972730a438d56149f48c2a865b31d444fe22250c2b1552c63"
    },
    {
      "id": "org.wikipedia",
      "name": "Wikipedia",
      "category": "Education",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
      "version": "r/50622-r-2026-12-02",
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
      "sha256": "16741bce50de62cd50dee015d4ff1d48708aabd5233760d36b3601903e37212f",
      "origin": "F-Droid",
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.wikipedia/en-US/icon_Z9wprwa6ZGVuIVGDvXIrqKTMPNP-9xliVcQ9RN9eOvs%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.wikipedia/",
      "iconSha256": "67dc29af06ba64656e215183bd722ba8a4cc3cd3fef7196255c43d44df5e3afb"
    },
    {
      "id": "de.danoeh.antennapod",
      "name": "AntennaPod",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "sha256": "61ebc5e7fba80c671e227363dd43b62ee0a1b572a5dcb66593877a9131765b95",
      "origin": "F-Droid",
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/de.danoeh.antennapod/en-US/icon_w44b41PyuNt3pI7Gh8zYHJrWgu__3HT7YSWZtttfenk%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/de.danoeh.antennapod/",
      "iconSha256": "c38e1be353f2b8db77a48ec687ccd81c9ad682efffdc74fb612599b6db5f7a79"
    },
    {
      "id": "org.schabi.newpipe",
      "name": "NewPipe",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "sha256": "576228432fd261ab3d34b30ea9d5a23b3d53022e18c98f5b5e2e18b885988f05",
      "origin": "F-Droid",
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.schabi.newpipe/en-US/icon_OHy4y1W-fJCNhHHOBCM9V_cxZNJJgbcNkB-x7UDTY9Q%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.schabi.newpipe/",
      "iconSha256": "387cb8cb55be7c908d8471ce04233d57f73164d24981b70d901fb1ed40d363d4"
    },
    {
      "id": "org.videolan.vlc",
      "name": "VLC",
      "category": "Media",
      "framework": "Android / Native",
      "status": "Blocked",
      "kind": "Static inspection",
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
      "reason": "External execution requires AET-062 admission.",
      "date": "2026-12-16",
      "reports": 0,
      "icon": "https://f-droid.org/repo/org.videolan.vlc/en-US/icon_yAfSvPRJukZzMMfUzvbYqwaD1XmHXNtiPBtuPVHW-6s%3D.png",
      "iconSource": "F-Droid official app listing",
      "iconPage": "https://f-droid.org/packages/org.videolan.vlc/",
      "iconSha256": "c807d2bcf449ba467330c7d4cef6d8ab0683d579875cdb623c1b6e3d51d6fbab"
    },
    {
      "id": "net.sourceforge.opencamera",
      "name": "Open Camera",
      "category": "Media",
      "framework": "Android",
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "status": "Blocked",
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
      "reason": "External execution requires AET-062 admission.",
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
      "hash": "8c9735cb",
      "date": "2026-12-21",
      "subject": "Distribute all former foundation tasks across M07–M16 and make M07 current"
    },
    {
      "hash": "dc6fd408",
      "date": "2026-12-21",
      "subject": "M07: compare Calculator startup across builds 100 and 101 and track Dock actions"
    },
    {
      "hash": "accbc9bb",
      "date": "2026-12-21",
      "subject": "M07: prepare private runtimes opportunistically and present APK icons in the Dock"
    },
    {
      "hash": "4e972b66",
      "date": "2026-12-21",
      "subject": "M07: preserve authenticated native Settings across first launch and reopen"
    },
    {
      "hash": "92bb1fae",
      "date": "2026-12-21",
      "subject": "M07: separate desktop installation from guest preparation and organize application cohorts"
    },
    {
      "hash": "e07ff0d6",
      "date": "2026-12-21",
      "subject": "AET-169: offer authenticated app language settings on demand and exercise web controls"
    },
    {
      "hash": "2328fcab",
      "date": "2026-12-21",
      "subject": "AET-169: exercise Contributors round trip and record denied browser handoff"
    },
    {
      "hash": "1c7a408a",
      "date": "2026-12-21",
      "subject": "AET-169: require denied browser receipt before Calculator recovery"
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
      "goal": "Install a package, open Calculator, follow nested screens and return with the calculation intact. Track startup and gesture latency.",
      "tasks": [
        [
          "AET-172",
          "Local navigation and session lifecycle",
          "In progress",
          175,
          "172-navegacao-local.md"
        ],
        [
          "AET-045",
          "Expand the reference APK set",
          "Conditional",
          48,
          "045-expansao-apks-proprios.md"
        ],
        [
          "AET-062",
          "Verify third-party APK admission",
          "In progress",
          65,
          "062-admissao-apks-terceiros.md"
        ],
        [
          "AET-070",
          "Verify real Android application flows",
          "Conditional",
          73,
          "070-compatibilidade-apps-reais.md"
        ],
        [
          "AET-118",
          "Stabilize native Android application compatibility before Flutter",
          "In progress",
          121,
          "118-android-native-stabilization.md"
        ],
        [
          "AET-154",
          "Maintain a progressive compatibility catalogue",
          "In progress",
          159,
          "154-catalogo-de-compatibilidade.md"
        ],
        [
          "AET-137",
          "Attribute Counter input latency across the presentation path",
          "In progress",
          142,
          "137-gestos.md"
        ],
        [
          "AET-142",
          "Reduce input and window resize latency",
          "In progress",
          147,
          "142-janelas.md"
        ],
        [
          "AET-152",
          "Measure click and typing latency",
          "Deferred",
          157,
          "152-latencia-de-interacao.md"
        ],
        [
          "AET-072",
          "Specify the AET v1 container",
          "In progress",
          75,
          "072-especificacao-aet.md"
        ],
        [
          "AET-073",
          "Verify APK signatures and extract signer identity",
          "In progress",
          76,
          "073-assinatura-apk.md"
        ],
        [
          "AET-074",
          "Install, list and remove an owned APK in an AET container",
          "In progress",
          77,
          "074-instalacao-aet.md"
        ],
        [
          "AET-082",
          "Compose disposable, reusable and persistent environments",
          "Planned",
          85,
          "082-ambientes-de-execucao.md"
        ],
        [
          "AET-083",
          "Define authorization by usage mode",
          "Planned",
          86,
          "083-politica-de-modos.md"
        ],
        [
          "AET-076",
          "Run an installed application from its container",
          "In progress",
          79,
          "076-execucao-instalada.md"
        ],
        [
          "AET-163",
          "Expose installed application operations",
          "Planned",
          166,
          "163-contrato-instalacoes.md"
        ],
        [
          "AET-078",
          "Run an AET container by double-clicking",
          "Planned",
          81,
          "078-abertura-aet.md"
        ],
        [
          "AET-079",
          "Generate an optional macOS app launcher",
          "In progress",
          82,
          "079-launcher-macos.md"
        ],
        [
          "AET-050",
          "Run the first owned Flutter APK in release mode",
          "Conditional",
          53,
          "050-flutter-apk-release.md"
        ],
        [
          "AET-043",
          "Measure startup, memory, CPU, IPC and frames",
          "In progress",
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
          "In progress",
          140,
          "135-cliente.md"
        ],
        [
          "AET-148",
          "Migrate session ownership to Rust",
          "In progress",
          153,
          "148-sessao-rust.md"
        ],
        [
          "AET-149",
          "Confine the hosted Android worker",
          "In progress",
          154,
          "149-confinamento-hospedado.md"
        ],
        [
          "AET-171",
          "Reopen installations across host volume renumbering",
          "In progress",
          174,
          "171-volume-apos-reinicio.md"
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
          "name": "Unit Converter Ultimate",
          "package": "com.physphil.android.unitconverterultimate",
          "version": "5.7.3 (50703)",
          "abi": "Unspecified",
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
      "goal": "Play, pause, seek and recover audio focus. Confirm that playback stops and resources are released.",
      "tasks": [
        [
          "AET-173",
          "Audio playback and focus",
          "Planned",
          176,
          "173-reproducao-audio.md"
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
          "name": "Phonograph Plus",
          "package": "player.phonograph.plus",
          "version": "1.12.1 (1121)",
          "abi": "ARM64",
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
      "goal": "Open, edit and reopen documents. Revoke URI access during a read and verify isolation.",
      "tasks": [
        [
          "AET-174",
          "Document providers and URI grants",
          "Planned",
          177,
          "174-documentos-grants.md"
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
          "Planned",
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
          "name": "Chaka Book Reader",
          "package": "net.timelegend.chaka.viewer.app",
          "version": "1.27.1a.29 (1754)",
          "abi": "ARM64",
          "flutter": false
        }
      ]
    },
    {
      "id": "M10",
      "title": "Editing & productivity",
      "goal": "Preserve selections, edits and local state across restarts. Compare typing and reopening with and without cache.",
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
          "name": "Fossify Notes Beta",
          "package": "org.fossify.notes",
          "version": "1.7.0 (13)",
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
          "name": "Notally · Minimalist Notes",
          "package": "com.omgodse.notally",
          "version": "6.2 (57)",
          "abi": "Unspecified",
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
          "flutter": false
        }
      ]
    },
    {
      "id": "M11",
      "title": "Connectivity & catalogues",
      "goal": "Browse a catalogue, cancel transfers and handle network loss without leaking data between sessions.",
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
          "name": "F-Droid Basic",
          "package": "org.fdroid.basic",
          "version": "2.1.0-alpha1 (2001001)",
          "abi": "ARM64",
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
      "goal": "Present a Flutter release build, compare frame pacing and verify video playback during resize.",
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
          "name": "Tux Paint",
          "package": "org.tuxpaint",
          "version": "0.9.35 (9350)",
          "abi": "ARM64",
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
      "goal": "Grant, deny and revoke access to cameras, microphones and sensors. Verify that observers stop.",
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
          "name": "Sensors Sandbox",
          "package": "com.mustafaali.sensorssandbox",
          "version": "1.8 (8)",
          "abi": "Unspecified",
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
      "goal": "Follow synthetic routes with location available, unavailable and revoked. Measure update costs.",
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
          "name": "Transportr - Public Transit",
          "package": "de.grobox.liberario",
          "version": "2.2.7 (131)",
          "abi": "ARM64",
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
      "goal": "Check notifications, cancellation and recovery after suspension. Measure idle memory and energy.",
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
          "name": "Thunderbird: Free Your Inbox",
          "package": "net.thunderbird.android",
          "version": "26.1 (36)",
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
      "goal": "Distinguish external links, custom tabs and embedded content. Replay earlier workflows across all three regimes, the CLI and Studio.",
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
          "name": "FOSS Browser",
          "package": "de.baumann.browser",
          "version": "25.2 (162)",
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
  ]
};
