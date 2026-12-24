package com.firefly.viewer;

import android.content.Context;
import android.opengl.GLSurfaceView;
import android.view.MotionEvent;

import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

public final class FireflyGLSurfaceView extends GLSurfaceView {
    public interface Listener {
        void onFirstFrame();
        void onStateUpdate(String state);
        void onNativeError(String message);
    }

    private final Listener listener;
    private final String assetsDir;
    private final float density;
    private boolean firstFrameReported;

    public FireflyGLSurfaceView(Context context, String assetsDir, Listener listener) {
        super(context);
        this.assetsDir = assetsDir;
        this.listener = listener;
        this.density = Math.max(1.0f, context.getResources().getDisplayMetrics().density);

        setEGLContextClientVersion(3);
        setEGLConfigChooser(8, 8, 8, 8, 0, 0);
        setPreserveEGLContextOnPause(true);
        setRenderer(new NativeRenderer());
        setRenderMode(RENDERMODE_CONTINUOUSLY);
    }

    public void sendCommand(final String cmd) {
        queueEvent(new Runnable() {
            @Override
            public void run() {
                String res = FireflyNative.nativeCommand(cmd);
                dispatchStateOrError(res);
            }
        });
    }

    public void capturePhoto(final String path, final Runnable onSaved, final ErrorCallback onError) {
        queueEvent(new Runnable() {
            @Override
            public void run() {
                String res = FireflyNative.nativeSavePhoto(path);
                if (res != null && res.startsWith("ERR:")) {
                    onError.onError(res.substring(4));
                } else {
                    onSaved.run();
                }
            }
        });
    }

    public interface ErrorCallback {
        void onError(String message);
    }

    @Override
    public void onPause() {
        queueEvent(new Runnable() {
            @Override
            public void run() {
                FireflyNative.nativePause();
            }
        });
        super.onPause();
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        final int action = event.getActionMasked();
        final float w = Math.max(1.0f, getWidth() / density);
        final float h = Math.max(1.0f, getHeight() / density);
        final double ms = event.getEventTime();

        if (action == MotionEvent.ACTION_MOVE) {
            final int count = event.getPointerCount();
            final int[] ids = new int[count];
            final float[] xs = new float[count];
            final float[] ys = new float[count];
            for (int i = 0; i < count; i++) {
                ids[i] = event.getPointerId(i);
                xs[i] = event.getX(i) / density;
                ys[i] = event.getY(i) / density;
            }
            queueEvent(new Runnable() {
                @Override
                public void run() {
                    for (int i = 0; i < count; i++) {
                        FireflyNative.nativePointer(1, ids[i], xs[i], ys[i], ms, w, h);
                    }
                }
            });
            return true;
        }

        if (action == MotionEvent.ACTION_CANCEL) {
            final int count = event.getPointerCount();
            final int[] ids = new int[count];
            for (int i = 0; i < count; i++) {
                ids[i] = event.getPointerId(i);
            }
            queueEvent(new Runnable() {
                @Override
                public void run() {
                    for (int i = 0; i < count; i++) {
                        FireflyNative.nativePointer(3, ids[i], 0f, 0f, ms, w, h);
                    }
                }
            });
            return true;
        }

        final int mapped;
        if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
            mapped = 0;
        } else if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP) {
            mapped = 2;
        } else {
            return super.onTouchEvent(event);
        }

        final int idx = event.getActionIndex();
        final int id = event.getPointerId(idx);
        final float x = event.getX(idx) / density;
        final float y = event.getY(idx) / density;
        queueEvent(new Runnable() {
            @Override
            public void run() {
                int hit = FireflyNative.nativePointer(mapped, id, x, y, ms, w, h);
                if (hit != 0) {
                    dispatchStateOrError(FireflyNative.nativeCommand("state"));
                }
            }
        });
        return true;
    }

    private void dispatchStateOrError(String res) {
        if (res == null || res.isEmpty()) {
            return;
        }
        if (res.startsWith("ERR:")) {
            listener.onNativeError(res.substring(4));
        } else {
            listener.onStateUpdate(res);
        }
    }

    private final class NativeRenderer implements Renderer {
        @Override
        public void onSurfaceCreated(GL10 gl, EGLConfig config) {
            String res = FireflyNative.nativeSurfaceCreated(assetsDir);
            if (res != null && res.startsWith("ERR:")) {
                listener.onNativeError(res.substring(4));
            }
        }

        @Override
        public void onSurfaceChanged(GL10 gl, int width, int height) {
            String res = FireflyNative.nativeSurfaceChanged(width, height);
            dispatchStateOrError(res);
        }

        @Override
        public void onDrawFrame(GL10 gl) {
            String err = FireflyNative.nativeDrawFrame();
            if (err != null && err.startsWith("ERR:")) {
                listener.onNativeError(err.substring(4));
                return;
            }
            if (!firstFrameReported) {
                firstFrameReported = true;
                listener.onFirstFrame();
            }
        }
    }
}
