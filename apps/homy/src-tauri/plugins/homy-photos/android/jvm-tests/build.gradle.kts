plugins {
    kotlin("jvm") version "2.2.10"
}

sourceSets {
    main {
        kotlin.srcDir("../src/main/java")
        kotlin.include("ch/homy/photos/Plan.kt")
    }
    test {
        kotlin.srcDir("../src/test/java")
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
}

tasks.test {
    testLogging { events("passed", "failed") }
}
