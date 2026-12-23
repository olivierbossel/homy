// The plugin's pure Kotlin (Plan.kt) and its JUnit tests, on a plain JVM: no Android SDK, NDK or
// Tauri build needed. Run: pnpm test:android-plugin:jvm
rootProject.name = "homy-photos-jvm-tests"

dependencyResolutionManagement {
    repositories { mavenCentral() }
}
