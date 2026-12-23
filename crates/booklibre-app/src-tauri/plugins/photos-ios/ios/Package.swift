// swift-tools-version:5.9
import PackageDescription

let package = Package(
  name: "booklibre-photos-ios",
  platforms: [.iOS(.v17)],
  products: [
    .library(name: "booklibre-photos-ios", type: .static, targets: ["booklibre-photos-ios"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "booklibre-photos-ios",
      dependencies: [.byName(name: "Tauri")],
      path: "Sources")
  ]
)
