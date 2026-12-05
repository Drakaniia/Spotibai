// swift-tools-version:5.7
// Unverified in v1 (no macOS/Xcode build environment; see docs/SPEC.md §7).

import PackageDescription

let package = Package(
  name: "tauri-plugin-spotibai-player",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-spotibai-player",
      type: .static,
      targets: ["tauri-plugin-spotibai-player"]
    )
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-spotibai-player",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources"
    )
  ]
)
