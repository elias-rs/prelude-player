# JNA e UniFFI encontram classes e campos por reflexão.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.auralis_ffi.** { *; }
-dontwarn java.awt.**
# A libVLC é chamada pelo código nativo.
-keep class org.videolan.libvlc.** { *; }
