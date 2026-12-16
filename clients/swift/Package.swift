// swift-tools-version: 6.0
//
// The Swift client of the Syndeo runtime's API v1. It depends only on Apple's
// Foundation and Security frameworks.

import PackageDescription

let package = Package(
    name: "SyndeoRuntime",
    platforms: [.macOS(.v13), .iOS(.v16)],
    products: [
        .library(name: "SyndeoRuntime", targets: ["SyndeoRuntime"])
    ],
    targets: [
        .target(name: "SyndeoRuntime"),
        .testTarget(name: "SyndeoRuntimeTests", dependencies: ["SyndeoRuntime"]),
    ]
)
