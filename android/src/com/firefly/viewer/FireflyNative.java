package com.firefly.viewer;

public final class FireflyNative {
    static {
        System.loadLibrary("firefly");
    }

    private FireflyNative() {}

    public static native String nativeSurfaceCreated(String assetsDir);

    public static native String nativeSurfaceChanged(int width, int height);

    public static native String nativeDrawFrame();

    public static native int nativePointer(
            int action, int id, float x, float y, double ms, float width, float height);

    public static native String nativeCommand(String cmd);

    public static native String nativeSavePhoto(String path);

    public static native void nativePause();
}
