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
      "hash": "452d8eb",
      "date": "2026-12-17",
      "subject": "Align 147 engineering tasks with the roadmap and publish Post-M06 evidence"
    },
    {
      "hash": "8366388",
      "date": "2026-12-16",
      "subject": "Close M06 after 43 graphical cases, 32 M05 cases and the M00 baseline"
    },
    {
      "hash": "ee07337",
      "date": "2026-12-16",
      "subject": "feat(engineering): add native dashboard, bounded journal views and selective requests"
    },
    {
      "hash": "f2f4752",
      "date": "2026-12-16",
      "subject": "Verify continuous resize, square and landscape layout and restored scrolling"
    },
    {
      "hash": "f8217d5",
      "date": "2026-12-16",
      "subject": "Resize the live Android Canvas and reclaim graphics quota after the final reference"
    },
    {
      "hash": "e84f1c1",
      "date": "2026-12-16",
      "subject": "Document M06 Input composition and full hosted regression"
    },
    {
      "hash": "2939138",
      "date": "2026-12-16",
      "subject": "Verify panel pixels, independent receipts and focused selection gestures"
    },
    {
      "hash": "10e430b",
      "date": "2026-12-16",
      "subject": "Composite the authorized Input selection panel over the retained Metal surface"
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
  "postM06": [
    [
      "AET-119",
      "Native window authority",
      "In progress",
      124
    ],
    [
      "AET-125",
      "On-demand capabilities",
      "In progress",
      130
    ],
    [
      "AET-130",
      "Core consolidation",
      "In progress",
      135
    ],
    [
      "AET-132",
      "Public launch path",
      "In progress",
      137
    ],
    [
      "AET-133",
      "Counter execution trace",
      "Completed",
      138
    ],
    [
      "AET-134",
      "Launch without global boot",
      "In progress",
      139
    ],
    [
      "AET-135",
      "Remove auxiliary ART",
      "In progress",
      140
    ],
    [
      "AET-136",
      "Worker activation",
      "In progress",
      141
    ],
    [
      "AET-137",
      "Click latency",
      "In progress",
      142
    ],
    [
      "AET-138",
      "Private WAL and revocation",
      "Investigating",
      143
    ],
    [
      "AET-139",
      "Protected storage and Keystore",
      "In progress",
      144
    ],
    [
      "AET-140",
      "SystemServer dependencies",
      "In progress",
      145
    ],
    [
      "AET-141",
      "Reuse and redundant work",
      "In progress",
      146
    ],
    [
      "AET-142",
      "Input and resizing",
      "In progress",
      147
    ],
    [
      "AET-143",
      "Frame pacing and idle costs",
      "In progress",
      148
    ],
    [
      "AET-144",
      "Service sharing",
      "Investigating",
      149
    ],
    [
      "AET-145",
      "Buffer transport",
      "Investigating",
      150
    ],
    [
      "AET-146",
      "Scaling and memory pressure",
      "Planned",
      151
    ],
    [
      "AET-147",
      "Dashboard and CLI",
      "Planned",
      152
    ]
  ]
};
