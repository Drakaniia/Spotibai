// swift-tools-version:5.7
// Unverified in v1 (no macOS/Xcode build environment; see docs/SPEC.md §6 & §9).

import PackageDescription

let package = Package(
  name: "tauri-plugin-spotibai-secure-store",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-spotibai-secure-store",
      type: .static,
      targets: ["tauri-plugin-spotibai-secure-store"]
    )
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-spotibai-secure-store",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources"
    )
  ]
)
