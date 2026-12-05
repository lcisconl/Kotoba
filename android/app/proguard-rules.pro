# JNA + UniFFI generated bindings are called reflectively from native code.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class app.kotoba.core.** { *; }
-dontwarn java.awt.**
