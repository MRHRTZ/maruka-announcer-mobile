buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        classpath("com.android.tools.build:gradle:9.5.2")
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10")
    }
}

allprojects {
    repositories {
        google()
        mavenCentral()
        // NewPipe's extractor, which finds the audio stream of a YouTube video.
        maven("https://jitpack.io")
    }
}

tasks.register("clean").configure {
    delete("build")
}

