package com.firefly.viewer;

import android.app.Activity;
import android.content.res.Configuration;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.Toast;

import java.io.File;

public final class MainActivity extends Activity implements FireflyGLSurfaceView.Listener {
    private HudView hud;
    private FireflyGLSurfaceView glView;
    private boolean fullscreen = false;
    private boolean photoBusy = false;
    private boolean activityResumed = false;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= 28) {
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(lp);
        }

        hud = new HudView(this, new HudView.Actions() {
            @Override
            public void onCommand(String cmd) {
                if (glView != null) {
                    glView.sendCommand(cmd);
                }
            }

            @Override
            public void onPhoto() {
                takePhoto();
            }

            @Override
            public void onFullscreen() {
                fullscreen = !fullscreen;
                applySystemBars();
            }
        });
        setContentView(hud.root);
        applySystemBars();
        extractAssetsAndStart();
    }

    @Override
    protected void onResume() {
        super.onResume();
        activityResumed = true;
        if (glView != null) {
            glView.onResume();
        }
        applySystemBars();
    }

    @Override
    protected void onPause() {
        activityResumed = false;
        if (glView != null) {
            glView.onPause();
        }
        super.onPause();
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        hud.updatePanelFold();
    }

    private void extractAssetsAndStart() {
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    File dir = AssetStore.ensureExtracted(
                            MainActivity.this,
                            new AssetStore.Progress() {
                                @Override
                                public void onProgress(final int pct, final String label) {
                                    runOnUiThread(new Runnable() {
                                        @Override
                                        public void run() {
                                            hud.updateLoading(pct, label);
                                        }
                                    });
                                }
                            });
                    final String path = dir.getAbsolutePath();
                    runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            hud.updateLoading(95, "OpenGL ES 3.0 编译着色器…");
                            startRenderer(path);
                        }
                    });
                } catch (Exception e) {
                    onNativeError("资源解包失败：" + e.getMessage());
                }
            }
        }, "FireflyAssets").start();
    }

    private void startRenderer(String assetsDir) {
        if (isFinishing() || isDestroyed()) {
            return;
        }
        glView = new FireflyGLSurfaceView(this, assetsDir, this);
        hud.glContainer.addView(
                glView,
                new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT));
        if (!activityResumed) {
            glView.onPause();
        }
    }

    private void takePhoto() {
        if (glView == null || photoBusy) {
            return;
        }
        photoBusy = true;
        final File tmp = new File(getCacheDir(), "firefly_capture.png");
        glView.capturePhoto(
                tmp.getAbsolutePath(),
                new Runnable() {
                    @Override
                    public void run() {
                        PhotoExporter.saveToGallery(
                                MainActivity.this,
                                tmp,
                                new PhotoExporter.Done() {
                                    @Override
                                    public void onDone(final String msg) {
                                        runOnUiThread(new Runnable() {
                                            @Override
                                            public void run() {
                                                photoBusy = false;
                                                Toast.makeText(
                                                        MainActivity.this,
                                                        msg,
                                                        Toast.LENGTH_SHORT).show();
                                            }
                                        });
                                    }
                                });
                    }
                },
                new FireflyGLSurfaceView.ErrorCallback() {
                    @Override
                    public void onError(final String message) {
                        runOnUiThread(new Runnable() {
                            @Override
                            public void run() {
                                photoBusy = false;
                                Toast.makeText(
                                        MainActivity.this,
                                        "拍照失败：" + message,
                                        Toast.LENGTH_SHORT).show();
                            }
                        });
                    }
                });
    }

    private void applySystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController ctrl = getWindow().getInsetsController();
            if (ctrl != null) {
                if (fullscreen) {
                    ctrl.hide(WindowInsets.Type.systemBars());
                    ctrl.setSystemBarsBehavior(
                            WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                } else {
                    ctrl.show(WindowInsets.Type.systemBars());
                }
            }
        } else {
            int flags = View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
            if (fullscreen) {
                flags |= View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION;
            }
            getWindow().getDecorView().setSystemUiVisibility(flags);
        }
    }

    @Override
    public void onFirstFrame() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                hud.showReady();
            }
        });
    }

    @Override
    public void onStateUpdate(final String state) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                hud.applyState(state);
            }
        });
    }

    @Override
    public void onNativeError(final String message) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                hud.showError(message);
            }
        });
    }
}
