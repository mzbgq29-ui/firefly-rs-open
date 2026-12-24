package com.firefly.viewer;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.PackageInfo;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.MediaStore;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

public final class MainActivity extends Activity implements FireflyGLSurfaceView.Listener {
    private static final String[] ASSET_FILES = {
        "流萤3.0.pmx",
        "脸.png",
        "头发.png",
        "衣服.png",
        "表情.png",
        "toon2.png",
        "toon3.png",
        "mc1.png",
        "mc3.png",
        "使用规则.txt"
    };

    private static final String[] CAM_LABELS = {"全身", "半身", "面部", "背面"};
    private static final String[] FACE_LABELS = {"温柔", "笑眼", "害羞", "坚定", "惊讶", "放松"};
    private static final String[] LIGHT_LABELS = {
        "星穹展示厅", "匹诺康尼黄金时刻", "秘密基地萤火夜"
    };
    private static final String[] WIND_LABELS = {"静谧", "柔风", "夜风"};
    private static final String[] QUALITY_LABELS = {"自动", "Ultra", "High", "Medium", "Low"};
    private static final String[] VOWEL_LABELS = {
        "元音口型", "口型 · あ", "口型 · い", "口型 · う", "口型 · え", "口型 · お"
    };

    private static final int COLOR_ICE = 0xFFADF9E7;
    private static final int COLOR_GOLD = 0xFFF6D89E;
    private static final int COLOR_TEXT = 0xFFEEF3FF;
    private static final int COLOR_MUTED = 0xFFC1C9DD;
    private static final int COLOR_DOT_OFF = 0xFF8290A6;

    private FrameLayout rootLayout;
    private FrameLayout glContainer;
    private FrameLayout hudLayer;
    private LinearLayout loadingOverlay;
    private TextView loadingText;
    private View loadingBarFill;

    private FireflyGLSurfaceView glView;

    private LinearLayout panelCard;
    private TextView foldChevron;
    private ScrollView panelScroll;
    private final TextView[] tabButtons = new TextView[3];
    private final View[] tabUnderlines = new View[3];
    private final LinearLayout[] tabPages = new LinearLayout[3];

    private final TextView[] camButtons = new TextView[4];
    private final TextView[] faceButtons = new TextView[6];
    private final LinearLayout[] lightButtons = new LinearLayout[3];
    private final TextView[] lightButtonTexts = new TextView[3];
    private final TextView[] windButtons = new TextView[3];
    private final TextView[] qualityButtons = new TextView[5];

    private TextView pauseButton;
    private TextView vowelButton;
    private ToggleChip autoChip;
    private ToggleChip lookChip;
    private ToggleChip motesChip;
    private TextView gpuText;
    private TextView creditsBody;
    private TextView creditsHeader;

    private LinearLayout identityBlock;
    private TextView statusText;
    private LinearLayout toolsRow;
    private View photoTool;
    private View screenTool;
    private View hideTool;

    private int activeTab = 0;
    private boolean folded = true;
    private boolean hudHidden = false;
    private boolean fullscreen = false;
    private boolean creditsOpen = false;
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

        buildUi();
        setContentView(rootLayout);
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
        updatePanelFold();
    }

    private void buildUi() {
        rootLayout = new FrameLayout(this);
        rootLayout.setBackgroundColor(0xFF0B1123);

        glContainer = new FrameLayout(this);
        rootLayout.addView(
                glContainer,
                new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT));

        hudLayer = new FrameLayout(this);
        hudLayer.setAlpha(0f);
        rootLayout.addView(
                hudLayer,
                new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT));

        final int basePad = dp(14);
        hudLayer.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                int l;
                int t;
                int r;
                int b;
                if (Build.VERSION.SDK_INT >= 30) {
                    android.graphics.Insets safe = insets.getInsets(
                            WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                    l = safe.left;
                    t = safe.top;
                    r = safe.right;
                    b = safe.bottom;
                } else {
                    l = insets.getSystemWindowInsetLeft();
                    t = insets.getSystemWindowInsetTop();
                    r = insets.getSystemWindowInsetRight();
                    b = insets.getSystemWindowInsetBottom();
                }
                v.setPadding(l + basePad, t + basePad, r + basePad, b + basePad);
                return insets;
            }
        });

        buildIdentityOverlay();
        buildToolsOverlay();
        buildControlPanel();
        buildLoadingOverlay();
    }

    private void buildIdentityOverlay() {
        identityBlock = new LinearLayout(this);
        identityBlock.setOrientation(LinearLayout.VERTICAL);

        TextView archive = new TextView(this);
        archive.setText("✦ 星穹档案 · ASTRAL ARCHIVE");
        archive.setTextColor(0xFFEFE5CD);
        archive.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        archive.setLetterSpacing(0.18f);
        archive.setShadowLayer(8f, 0f, 2f, 0xCC080B20);
        identityBlock.addView(archive);

        TextView stars = new TextView(this);
        stars.setText("✦ ✦ ✦ ✦ ✦");
        stars.setTextColor(COLOR_GOLD);
        stars.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f);
        stars.setLetterSpacing(0.16f);
        LinearLayout.LayoutParams starsLp = wrapLp();
        starsLp.topMargin = dp(8);
        identityBlock.addView(stars, starsLp);

        TextView name = new TextView(this);
        name.setText("流萤");
        name.setTypeface(Typeface.SERIF, Typeface.BOLD);
        name.setTextColor(0xFFF6F8FF);
        name.setTextSize(TypedValue.COMPLEX_UNIT_SP, 30f);
        name.setLetterSpacing(0.14f);
        name.setShadowLayer(12f, 0f, 3f, 0xCC080B20);
        identityBlock.addView(name);

        TextView eng = new TextView(this);
        eng.setText("FIREFLY");
        eng.setTypeface(Typeface.SERIF);
        eng.setTextColor(COLOR_ICE);
        eng.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f);
        eng.setLetterSpacing(0.45f);
        identityBlock.addView(eng);

        statusText = new TextView(this);
        statusText.setText("星穹展示厅  /  温柔");
        statusText.setTextColor(0xFFE6EEFF);
        statusText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        statusText.setLetterSpacing(0.08f);
        statusText.setShadowLayer(6f, 0f, 1f, 0xCC080B20);
        LinearLayout.LayoutParams statusLp = wrapLp();
        statusLp.topMargin = dp(6);
        identityBlock.addView(statusText, statusLp);

        TextView rights = new TextView(this);
        rights.setText("非商业渲染研究 · Rust 原生 OpenGL ES 3.0\n模型版权 © miHoYo · 模型编辑 神帝宇 · 模之屋官方发布");
        rights.setTextColor(0xD8EEF4FF);
        rights.setTextSize(TypedValue.COMPLEX_UNIT_SP, 9.5f);
        rights.setLineSpacing(dp(2), 1f);
        rights.setShadowLayer(6f, 0f, 1f, 0xCC080B20);
        LinearLayout.LayoutParams rightsLp = wrapLp();
        rightsLp.topMargin = dp(8);
        identityBlock.addView(rights, rightsLp);

        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.gravity = Gravity.BOTTOM | Gravity.START;
        lp.rightMargin = dp(160);
        hudLayer.addView(identityBlock, lp);
    }

    private void buildToolsOverlay() {
        toolsRow = new LinearLayout(this);
        toolsRow.setOrientation(LinearLayout.HORIZONTAL);
        toolsRow.setGravity(Gravity.CENTER_VERTICAL);

        photoTool = makeCircleTool(IconView.ICON_CAMERA, "拍照保存", new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                takePhoto();
            }
        });
        screenTool = makeCircleTool(IconView.ICON_FULLSCREEN, "全屏切换", new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                fullscreen = !fullscreen;
                applySystemBars();
            }
        });
        hideTool = makeCircleTool(IconView.ICON_EYE, "纯净模式", new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                togglePureMode();
            }
        });

        LinearLayout.LayoutParams gap = new LinearLayout.LayoutParams(dp(44), dp(44));
        gap.rightMargin = dp(8);
        toolsRow.addView(photoTool, gap);
        toolsRow.addView(screenTool, gap);
        toolsRow.addView(hideTool, new LinearLayout.LayoutParams(dp(44), dp(44)));

        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.gravity = Gravity.BOTTOM | Gravity.END;
        hudLayer.addView(toolsRow, lp);
    }

    private View makeCircleTool(int iconType, String desc, View.OnClickListener onClick) {
        IconView view = new IconView(this, iconType);
        view.setContentDescription(desc);
        GradientDrawable bg = new GradientDrawable(
                GradientDrawable.Orientation.TL_BR, new int[]{0xDD18273E, 0xE20B1025});
        bg.setShape(GradientDrawable.OVAL);
        bg.setStroke(dp(1), 0x4DB5DBE3);
        view.setBackground(bg);
        view.setOnClickListener(onClick);
        return view;
    }

    private void buildControlPanel() {
        panelCard = new LinearLayout(this);
        panelCard.setOrientation(LinearLayout.VERTICAL);
        panelCard.setBackground(makePanelBg());
        panelCard.setClickable(true);

        // Header button: ✧ 观赏设置 ▾
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setPadding(dp(14), dp(9), dp(14), dp(9));
        header.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                folded = !folded;
                updatePanelFold();
            }
        });

        TextView star = new TextView(this);
        star.setText("✧");
        star.setTextColor(COLOR_GOLD);
        star.setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f);
        header.addView(star);

        TextView title = new TextView(this);
        title.setText("观赏设置");
        title.setTextColor(COLOR_GOLD);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f);
        title.setLetterSpacing(0.18f);
        LinearLayout.LayoutParams titleLp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        titleLp.leftMargin = dp(8);
        titleLp.rightMargin = dp(10);
        header.addView(title, titleLp);

        foldChevron = new TextView(this);
        foldChevron.setText("▾");
        foldChevron.setTextColor(0xFFE4E1DB);
        foldChevron.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f);
        header.addView(foldChevron);

        panelCard.addView(
                header,
                new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // Expandable scrollable body
        panelScroll = new ScrollView(this);
        panelScroll.setVerticalScrollBarEnabled(false);

        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(dp(14), dp(2), dp(14), dp(14));

        // Navigation tabs: 镜头 | 神情 | 舞台
        LinearLayout navRow = new LinearLayout(this);
        navRow.setOrientation(LinearLayout.HORIZONTAL);
        String[] tabs = {"镜头", "神情", "舞台"};
        for (int i = 0; i < 3; i++) {
            final int idx = i;
            LinearLayout tabWrap = new LinearLayout(this);
            tabWrap.setOrientation(LinearLayout.VERTICAL);
            tabWrap.setGravity(Gravity.CENTER_HORIZONTAL);
            tabWrap.setOnClickListener(new View.OnClickListener() {
                @Override
                public void onClick(View v) {
                    activeTab = idx;
                    updateTabUi();
                }
            });

            TextView tv = new TextView(this);
            tv.setText(tabs[i]);
            tv.setGravity(Gravity.CENTER);
            tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f);
            tv.setLetterSpacing(0.2f);
            tv.setPadding(dp(4), dp(6), dp(4), dp(7));
            tabWrap.addView(
                    tv,
                    new LinearLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.WRAP_CONTENT));

            View bar = new View(this);
            LinearLayout.LayoutParams barLp = new LinearLayout.LayoutParams(dp(44), dp(2));
            tabWrap.addView(bar, barLp);

            tabButtons[i] = tv;
            tabUnderlines[i] = bar;
            navRow.addView(
                    tabWrap,
                    new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        }
        body.addView(
                navRow,
                new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        View divider = new View(this);
        divider.setBackgroundColor(0x2EC2E2FF);
        body.addView(
                divider,
                new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)));

        buildTabCamera(body);
        buildTabFace(body);
        buildTabStage(body);
        buildCreditsSection(body);

        panelScroll.addView(
                body,
                new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        panelCard.addView(
                panelScroll,
                new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        FrameLayout.LayoutParams panelLp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        panelLp.gravity = Gravity.TOP | Gravity.END;
        hudLayer.addView(panelCard, panelLp);

        updateTabUi();
        updatePanelFold();
    }

    private void buildTabCamera(LinearLayout parent) {
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(makeSectionTitle("取景"));

        for (int row = 0; row < 2; row++) {
            LinearLayout r = makeGridRow(row > 0 ? dp(7) : 0);
            for (int col = 0; col < 2; col++) {
                final int idx = row * 2 + col;
                TextView btn = makeActionButton(CAM_LABELS[idx], dp(40), 13.5f);
                btn.setOnClickListener(new View.OnClickListener() {
                    @Override
                    public void onClick(View v) {
                        sendCmd("cam" + idx);
                    }
                });
                camButtons[idx] = btn;
                addGridItem(r, btn, col == 0 ? dp(7) : 0);
            }
            page.addView(r);
        }

        LinearLayout footer = makeGridRow(dp(12));
        TextView resetBtn = makeActionButton("↺  重置", dp(38), 13f);
        resetBtn.setBackground(makePillBg(0x14BBDEF3, 0x66C5DCE4));
        resetBtn.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("reset");
            }
        });
        addGridItem(footer, resetBtn, dp(7));

        pauseButton = makeActionButton("Ⅱ  暂停", dp(38), 13f);
        pauseButton.setBackground(makePillBg(0xFFECE3CF, 0xFFECE3CF));
        pauseButton.setTextColor(0xFF212638);
        pauseButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("pause");
            }
        });
        addGridItem(footer, pauseButton, 0);
        page.addView(footer);

        tabPages[0] = page;
        parent.addView(page);
    }

    private void buildTabFace(LinearLayout parent) {
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(makeSectionTitle("神情"));

        for (int row = 0; row < 2; row++) {
            LinearLayout r = makeGridRow(row > 0 ? dp(7) : 0);
            for (int col = 0; col < 3; col++) {
                final int idx = row * 3 + col;
                TextView btn = makeActionButton(FACE_LABELS[idx], dp(36), 13f);
                btn.setOnClickListener(new View.OnClickListener() {
                    @Override
                    public void onClick(View v) {
                        sendCmd("face" + idx);
                    }
                });
                faceButtons[idx] = btn;
                addGridItem(r, btn, col < 2 ? dp(7) : 0);
            }
            page.addView(r);
        }

        page.addView(makeSectionTitle("细节"));

        LinearLayout row1 = makeGridRow(0);
        TextView blinkBtn = makeActionButton("立即眨眼", dp(36), 12.5f);
        blinkBtn.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("blink");
            }
        });
        addGridItem(row1, blinkBtn, dp(7));

        vowelButton = makeActionButton("元音口型", dp(36), 12.5f);
        vowelButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("vowel");
            }
        });
        addGridItem(row1, vowelButton, 0);
        page.addView(row1);

        LinearLayout row2 = makeGridRow(dp(7));
        autoChip = makeToggleChip("自动眨眼", new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("auto");
            }
        });
        addGridItem(row2, autoChip.root, dp(7));

        lookChip = makeToggleChip("视线跟随", new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("look");
            }
        });
        addGridItem(row2, lookChip.root, 0);
        page.addView(row2);

        tabPages[1] = page;
        parent.addView(page);
    }

    private void buildTabStage(LinearLayout parent) {
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(makeSectionTitle("灯光"));

        int[][] swatches = {
            {0xFF141233, 0xFF7488D6, 0xFFEDECFF},
            {0xFF4F1C4C, 0xFFD28558, 0xFFFEE4A6},
            {0xFF081333, 0xFF127070, 0xFF73FFD9}
        };

        for (int i = 0; i < 3; i++) {
            final int idx = i;
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(dp(10), dp(7), dp(10), dp(7));
            row.setMinimumHeight(dp(38));
            row.setBackground(makeButtonBg(false));
            row.setOnClickListener(new View.OnClickListener() {
                @Override
                public void onClick(View v) {
                    sendCmd("light" + idx);
                }
            });

            View swatch = new View(this);
            GradientDrawable sd = new GradientDrawable(
                    GradientDrawable.Orientation.TL_BR, swatches[i]);
            sd.setCornerRadius(dp(3));
            swatch.setBackground(sd);
            LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(dp(36), dp(18));
            slp.rightMargin = dp(11);
            row.addView(swatch, slp);

            TextView label = new TextView(this);
            label.setText(LIGHT_LABELS[i]);
            label.setTextColor(COLOR_TEXT);
            label.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
            row.addView(label);

            lightButtons[i] = row;
            lightButtonTexts[i] = label;

            LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            if (i > 0) {
                rlp.topMargin = dp(6);
            }
            page.addView(row, rlp);
        }

        page.addView(makeSectionTitle("微风"));
        LinearLayout windRow = makeGridRow(0);
        for (int i = 0; i < 3; i++) {
            final int idx = i;
            TextView btn = makeActionButton(WIND_LABELS[i], dp(35), 13f);
            btn.setOnClickListener(new View.OnClickListener() {
                @Override
                public void onClick(View v) {
                    sendCmd("wind" + idx);
                }
            });
            windButtons[i] = btn;
            addGridItem(windRow, btn, i < 2 ? dp(7) : 0);
        }
        page.addView(windRow);

        page.addView(makeSectionTitle("画质"));
        TextView autoQual = makeActionButton(QUALITY_LABELS[0], dp(34), 12.5f);
        autoQual.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("quality0");
            }
        });
        qualityButtons[0] = autoQual;
        page.addView(
                autoQual,
                new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        LinearLayout qRow = makeGridRow(dp(6));
        for (int i = 1; i < 5; i++) {
            final int idx = i;
            TextView btn = makeActionButton(QUALITY_LABELS[i], dp(33), 11f);
            btn.setOnClickListener(new View.OnClickListener() {
                @Override
                public void onClick(View v) {
                    sendCmd("quality" + idx);
                }
            });
            qualityButtons[i] = btn;
            addGridItem(qRow, btn, i < 4 ? dp(5) : 0);
        }
        page.addView(qRow);

        motesChip = makeToggleChip("萤火微粒", new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                sendCmd("motes");
            }
        });
        LinearLayout.LayoutParams motesLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        motesLp.topMargin = dp(10);
        page.addView(motesChip.root, motesLp);

        gpuText = new TextView(this);
        gpuText.setText("OpenGL ES 3.0 原生管线初始化中…");
        gpuText.setTextColor(COLOR_MUTED);
        gpuText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        gpuText.setGravity(Gravity.CENTER);
        LinearLayout.LayoutParams gpuLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        gpuLp.topMargin = dp(8);
        page.addView(gpuText, gpuLp);

        tabPages[2] = page;
        parent.addView(page);
    }

    private void buildCreditsSection(LinearLayout parent) {
        View sep = new View(this);
        sep.setBackgroundColor(0x3DB5DBE3);
        LinearLayout.LayoutParams sepLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(1));
        sepLp.topMargin = dp(12);
        parent.addView(sep, sepLp);

        creditsHeader = new TextView(this);
        creditsHeader.setText("▸ 版权与借物表");
        creditsHeader.setTextColor(0xFFE5D9C1);
        creditsHeader.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        creditsHeader.setPadding(0, dp(9), 0, dp(4));
        creditsHeader.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                creditsOpen = !creditsOpen;
                creditsHeader.setText(creditsOpen ? "▾ 版权与借物表" : "▸ 版权与借物表");
                creditsBody.setVisibility(creditsOpen ? View.VISIBLE : View.GONE);
                adjustPanelHeight();
            }
        });
        parent.addView(creditsHeader);

        creditsBody = new TextView(this);
        creditsBody.setText(
                "《崩坏：星穹铁道》流萤 3.0\n"
                        + "角色模型及贴图 © miHoYo / HoYoverse\n"
                        + "发布 · 模之屋《崩坏：星穹铁道》官方\n"
                        + "模型编辑 · 神帝宇\n"
                        + "渲染与待机 · firefly-rs (纯 Rust OpenGL ES 3.0)\n"
                        + "架构参考 · Robin in C (Apache-2.0)\n\n"
                        + "仅供非商业同人学习与实时渲染技术展示，禁止商用与二次配布。");
        creditsBody.setTextColor(0xFFCEDBEA);
        creditsBody.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        creditsBody.setLineSpacing(dp(2), 1f);
        creditsBody.setPadding(0, dp(4), 0, dp(2));
        creditsBody.setVisibility(View.GONE);
        parent.addView(creditsBody);
    }

    private void buildLoadingOverlay() {
        loadingOverlay = new LinearLayout(this);
        loadingOverlay.setOrientation(LinearLayout.VERTICAL);
        loadingOverlay.setGravity(Gravity.CENTER);
        loadingOverlay.setPadding(dp(28), dp(28), dp(28), dp(28));
        GradientDrawable bg = new GradientDrawable(
                GradientDrawable.Orientation.TOP_BOTTOM, new int[]{0xFF1F364B, 0xFF0B1021});
        loadingOverlay.setBackground(bg);

        TextView glyph = new TextView(this);
        glyph.setText("✧");
        glyph.setTextColor(COLOR_ICE);
        glyph.setTextSize(TypedValue.COMPLEX_UNIT_SP, 54f);
        glyph.setTypeface(Typeface.SERIF);
        glyph.setShadowLayer(24f, 0f, 0f, 0xCC7DFADD);
        loadingOverlay.addView(glyph, wrapLp());

        FrameLayout barTrack = new FrameLayout(this);
        barTrack.setBackgroundColor(0x28FFFFFF);
        LinearLayout.LayoutParams trackLp = new LinearLayout.LayoutParams(dp(220), dp(3));
        trackLp.topMargin = dp(18);
        loadingBarFill = new View(this);
        loadingBarFill.setBackgroundColor(COLOR_GOLD);
        barTrack.addView(loadingBarFill, new FrameLayout.LayoutParams(dp(8), dp(3)));
        loadingOverlay.addView(barTrack, trackLp);

        loadingText = new TextView(this);
        loadingText.setText("00%  ·  正在准备流萤模型资源…");
        loadingText.setTextColor(0xFFE6EEFF);
        loadingText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
        loadingText.setLetterSpacing(0.12f);
        loadingText.setGravity(Gravity.CENTER);
        LinearLayout.LayoutParams msgLp = wrapLp();
        msgLp.topMargin = dp(14);
        loadingOverlay.addView(loadingText, msgLp);

        rootLayout.addView(
                loadingOverlay,
                new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT));
    }

    private void extractAssetsAndStart() {
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    File dir = ensureExtractedAssets();
                    final String path = dir.getAbsolutePath();
                    runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            updateLoadingProgress(95, "OpenGL ES 3.0 编译着色器…");
                            startRenderer(path);
                        }
                    });
                } catch (final Exception e) {
                    onNativeError("资源解包失败：" + e.getMessage());
                }
            }
        }, "FireflyAssets").start();
    }

    private File ensureExtractedAssets() throws IOException {
        File dir = new File(getFilesDir(), "assets");
        if (!dir.exists() && !dir.mkdirs()) {
            throw new IOException("无法创建目录 " + dir.getAbsolutePath());
        }
        String stamp = buildVersionStamp();
        File marker = new File(dir, ".assets_stamp");
        boolean valid = marker.isFile() && stamp.equals(readSmallFile(marker));
        if (valid) {
            for (String name : ASSET_FILES) {
                if (!new File(dir, name).isFile()) {
                    valid = false;
                    break;
                }
            }
        }
        if (valid) {
            updateLoadingProgress(88, "复用本地模型缓存");
            return dir;
        }
        byte[] buf = new byte[32768];
        for (int i = 0; i < ASSET_FILES.length; i++) {
            final String name = ASSET_FILES[i];
            final int pct = (i + 1) * 85 / ASSET_FILES.length;
            updateLoadingProgress(pct, name);
            File out = new File(dir, name);
            try (InputStream in = getAssets().open(name);
                 OutputStream os = new FileOutputStream(out)) {
                int n;
                while ((n = in.read(buf)) > 0) {
                    os.write(buf, 0, n);
                }
            }
        }
        try (OutputStream os = new FileOutputStream(marker)) {
            os.write(stamp.getBytes(StandardCharsets.UTF_8));
        }
        return dir;
    }

    private String buildVersionStamp() {
        try {
            PackageInfo info = getPackageManager().getPackageInfo(getPackageName(), 0);
            long code = Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode;
            return info.versionName + "-" + code + "-" + info.lastUpdateTime;
        } catch (Exception e) {
            return "v1";
        }
    }

    private static String readSmallFile(File f) {
        try (FileInputStream in = new FileInputStream(f)) {
            byte[] data = new byte[(int) Math.min(256, f.length())];
            int n = in.read(data);
            return n > 0 ? new String(data, 0, n, StandardCharsets.UTF_8) : "";
        } catch (IOException e) {
            return "";
        }
    }

    private void updateLoadingProgress(final int pct, final String label) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                ViewGroup.LayoutParams lp = loadingBarFill.getLayoutParams();
                lp.width = Math.max(dp(6), dp(220) * pct / 100);
                loadingBarFill.setLayoutParams(lp);
                loadingText.setText(String.format(Locale.US, "%02d%%  ·  %s", pct, label));
            }
        });
    }

    private void startRenderer(String assetsDir) {
        if (isFinishing() || isDestroyed()) {
            return;
        }
        glView = new FireflyGLSurfaceView(this, assetsDir, this);
        glContainer.addView(
                glView,
                new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT));
        if (!activityResumed) {
            glView.onPause();
        }
    }

    private void sendCmd(String cmd) {
        if (glView != null) {
            glView.sendCommand(cmd);
        }
    }

    private void updateTabUi() {
        for (int i = 0; i < 3; i++) {
            boolean active = i == activeTab;
            tabButtons[i].setTextColor(active ? COLOR_ICE : COLOR_MUTED);
            tabUnderlines[i].setBackgroundColor(active ? COLOR_ICE : 0x00000000);
            tabPages[i].setVisibility(active ? View.VISIBLE : View.GONE);
        }
        adjustPanelHeight();
    }

    private void updatePanelFold() {
        panelScroll.setVisibility(folded ? View.GONE : View.VISIBLE);
        foldChevron.setText(folded ? "▾" : "▴");
        FrameLayout.LayoutParams lp = (FrameLayout.LayoutParams) panelCard.getLayoutParams();
        if (folded) {
            lp.width = ViewGroup.LayoutParams.WRAP_CONTENT;
            lp.height = ViewGroup.LayoutParams.WRAP_CONTENT;
        } else {
            int maxW = Math.min(dp(286), getResources().getDisplayMetrics().widthPixels - dp(28));
            lp.width = maxW;
            lp.height = ViewGroup.LayoutParams.WRAP_CONTENT;
        }
        panelCard.setLayoutParams(lp);
        adjustPanelHeight();
    }

    private void adjustPanelHeight() {
        if (folded) {
            return;
        }
        ViewGroup.LayoutParams slp = panelScroll.getLayoutParams();
        slp.height = ViewGroup.LayoutParams.WRAP_CONTENT;
        panelScroll.setLayoutParams(slp);
        final int maxH = (int) (getResources().getDisplayMetrics().heightPixels * 0.66f);
        panelCard.post(new Runnable() {
            @Override
            public void run() {
                if (!folded && panelCard.getHeight() > maxH) {
                    ViewGroup.LayoutParams lp = panelScroll.getLayoutParams();
                    lp.height = Math.max(dp(160), maxH - dp(48));
                    panelScroll.setLayoutParams(lp);
                }
            }
        });
    }

    private void togglePureMode() {
        hudHidden = !hudHidden;
        int vis = hudHidden ? View.GONE : View.VISIBLE;
        identityBlock.setVisibility(vis);
        panelCard.setVisibility(vis);
        photoTool.setVisibility(vis);
        screenTool.setVisibility(vis);
        hideTool.setAlpha(hudHidden ? 0.28f : 1.0f);
        if (hudHidden) {
            Toast.makeText(this, "纯净模式：点击右下角眼睛恢复界面", Toast.LENGTH_SHORT).show();
        }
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
                        savePngToGallery(tmp);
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

    private void savePngToGallery(final File tmp) {
        new Thread(new Runnable() {
            @Override
            public void run() {
                String stamp = new SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US)
                        .format(new Date());
                String fileName = "Firefly_" + stamp + ".png";
                String message;
                try {
                    if (Build.VERSION.SDK_INT >= 29) {
                        ContentValues cv = new ContentValues();
                        cv.put(MediaStore.Images.Media.DISPLAY_NAME, fileName);
                        cv.put(MediaStore.Images.Media.MIME_TYPE, "image/png");
                        cv.put(
                                MediaStore.Images.Media.RELATIVE_PATH,
                                Environment.DIRECTORY_PICTURES + "/Firefly");
                        cv.put(MediaStore.Images.Media.IS_PENDING, 1);
                        ContentResolver cr = getContentResolver();
                        Uri uri = cr.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, cv);
                        if (uri == null) {
                            throw new IOException("MediaStore 写入失败");
                        }
                        try (InputStream in = new FileInputStream(tmp);
                             OutputStream out = cr.openOutputStream(uri)) {
                            if (out == null) {
                                throw new IOException("无法打开输出流");
                            }
                            copyStream(in, out);
                        }
                        cv.clear();
                        cv.put(MediaStore.Images.Media.IS_PENDING, 0);
                        cr.update(uri, cv, null, null);
                        message = "已保存到相册 Pictures/Firefly/" + fileName;
                    } else {
                        File dir = getExternalFilesDir(Environment.DIRECTORY_PICTURES);
                        if (dir == null) {
                            dir = getFilesDir();
                        }
                        File dst = new File(dir, fileName);
                        try (InputStream in = new FileInputStream(tmp);
                             OutputStream out = new FileOutputStream(dst)) {
                            copyStream(in, out);
                        }
                        message = "已保存：" + dst.getAbsolutePath();
                    }
                } catch (Exception e) {
                    message = "保存相册失败：" + e.getMessage();
                }
                final String finalMsg = message;
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        photoBusy = false;
                        Toast.makeText(MainActivity.this, finalMsg, Toast.LENGTH_SHORT).show();
                    }
                });
            }
        }, "FireflyPhoto").start();
    }

    private static void copyStream(InputStream in, OutputStream out) throws IOException {
        byte[] buf = new byte[32768];
        int n;
        while ((n = in.read(buf)) > 0) {
            out.write(buf, 0, n);
        }
    }

    @Override
    public void onFirstFrame() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                updateLoadingProgress(100, "就绪");
                loadingOverlay.animate()
                        .alpha(0f)
                        .setDuration(360)
                        .withEndAction(new Runnable() {
                            @Override
                            public void run() {
                                loadingOverlay.setVisibility(View.GONE);
                            }
                        })
                        .start();
                hudLayer.animate().alpha(1f).setDuration(420).start();
            }
        });
    }

    @Override
    public void onStateUpdate(final String state) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                applyState(state);
            }
        });
    }

    @Override
    public void onNativeError(final String message) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                loadingOverlay.setVisibility(View.VISIBLE);
                loadingOverlay.setAlpha(1f);
                loadingText.setText("渲染初始化失败\n" + message);
                loadingText.setLetterSpacing(0.02f);
            }
        });
    }

    private void applyState(String state) {
        String[] parts = state.split("\\|", -1);
        if (parts.length < 11) {
            return;
        }
        int preset = parseInt(parts[0], 0);
        int lighting = parseInt(parts[1], 0);
        int face = parseInt(parts[2], 0);
        int breeze = parseInt(parts[3], 1);
        int tier = parseInt(parts[4], 0);
        int vowel = parseInt(parts[5], 0);
        boolean look = "1".equals(parts[6]);
        boolean auto = "1".equals(parts[7]);
        boolean motes = "1".equals(parts[8]);
        boolean paused = "1".equals(parts[9]);
        String profile = parts[10];

        for (int i = 0; i < camButtons.length; i++) {
            styleSelectable(camButtons[i], i == preset);
        }
        for (int i = 0; i < faceButtons.length; i++) {
            styleSelectable(faceButtons[i], i == face);
        }
        for (int i = 0; i < lightButtons.length; i++) {
            boolean on = i == lighting;
            lightButtons[i].setBackground(makeButtonBg(on));
            lightButtonTexts[i].setTextColor(on ? COLOR_ICE : COLOR_TEXT);
        }
        for (int i = 0; i < windButtons.length; i++) {
            styleSelectable(windButtons[i], i == breeze);
        }
        for (int i = 0; i < qualityButtons.length; i++) {
            styleSelectable(qualityButtons[i], i == tier);
        }

        vowelButton.setText(VOWEL_LABELS[Math.max(0, Math.min(VOWEL_LABELS.length - 1, vowel))]);
        styleSelectable(vowelButton, vowel != 0);
        autoChip.setActive(auto);
        lookChip.setActive(look);
        motesChip.setActive(motes);
        pauseButton.setText(paused ? "▶  继续" : "Ⅱ  暂停");

        String lightName = LIGHT_LABELS[Math.max(0, Math.min(LIGHT_LABELS.length - 1, lighting))];
        String faceName = FACE_LABELS[Math.max(0, Math.min(FACE_LABELS.length - 1, face))];
        statusText.setText(lightName + "  /  " + faceName);
        gpuText.setText(profile + " · GLES 3.0");
    }

    private static int parseInt(String s, int fallback) {
        try {
            return Integer.parseInt(s);
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    private void styleSelectable(TextView btn, boolean active) {
        btn.setBackground(makeButtonBg(active));
        btn.setTextColor(active ? COLOR_ICE : COLOR_TEXT);
    }

    private TextView makeSectionTitle(String text) {
        TextView tv = new TextView(this);
        tv.setText("◆  " + text);
        tv.setTextColor(0xFFADC0DB);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        tv.setLetterSpacing(0.16f);
        LinearLayout.LayoutParams lp = wrapLp();
        lp.topMargin = dp(13);
        lp.bottomMargin = dp(7);
        tv.setLayoutParams(lp);
        return tv;
    }

    private TextView makeActionButton(String label, int minHeightPx, float textSp) {
        TextView btn = new TextView(this);
        btn.setText(label);
        btn.setGravity(Gravity.CENTER);
        btn.setTextColor(COLOR_TEXT);
        btn.setTextSize(TypedValue.COMPLEX_UNIT_SP, textSp);
        btn.setMinimumHeight(minHeightPx);
        btn.setPadding(dp(6), dp(6), dp(6), dp(6));
        btn.setBackground(makeButtonBg(false));
        return btn;
    }

    private ToggleChip makeToggleChip(String label, View.OnClickListener onClick) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.HORIZONTAL);
        box.setGravity(Gravity.CENTER);
        box.setMinimumHeight(dp(36));
        box.setPadding(dp(8), dp(6), dp(8), dp(6));
        box.setBackground(makeButtonBg(false));
        box.setOnClickListener(onClick);

        TextView tv = new TextView(this);
        tv.setText(label);
        tv.setTextColor(COLOR_TEXT);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
        box.addView(tv);

        View dot = new View(this);
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(dp(6), dp(6));
        dlp.leftMargin = dp(7);
        box.addView(dot, dlp);

        return new ToggleChip(box, tv, dot);
    }

    private final class ToggleChip {
        final LinearLayout root;
        final TextView label;
        final View dot;

        ToggleChip(LinearLayout root, TextView label, View dot) {
            this.root = root;
            this.label = label;
            this.dot = dot;
        }

        void setActive(boolean on) {
            root.setBackground(makeButtonBg(on));
            label.setTextColor(on ? COLOR_ICE : COLOR_TEXT);
            GradientDrawable d = new GradientDrawable();
            d.setShape(GradientDrawable.OVAL);
            d.setColor(on ? COLOR_ICE : COLOR_DOT_OFF);
            dot.setBackground(d);
        }
    }

    private LinearLayout makeGridRow(int topMarginPx) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.topMargin = topMarginPx;
        row.setLayoutParams(lp);
        return row;
    }

    private void addGridItem(LinearLayout row, View child, int rightMarginPx) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        lp.rightMargin = rightMarginPx;
        row.addView(child, lp);
    }

    private GradientDrawable makePanelBg() {
        GradientDrawable d = new GradientDrawable(
                GradientDrawable.Orientation.TL_BR, new int[]{0xDE18273E, 0xE60B1025});
        float rLarge = dp(18);
        float rSmall = dp(4);
        d.setCornerRadii(new float[]{
            rLarge, rLarge, rSmall, rSmall, rLarge, rLarge, rSmall, rSmall
        });
        d.setStroke(dp(1), 0x45B5DBE3);
        return d;
    }

    private GradientDrawable makeButtonBg(boolean active) {
        GradientDrawable d = new GradientDrawable();
        d.setCornerRadius(dp(5));
        if (active) {
            d.setColor(0x2E78FFE3);
            d.setStroke(dp(1), 0x9089F1DA);
        } else {
            d.setColor(0x18BBDEF3);
            d.setStroke(dp(1), 0x00000000);
        }
        return d;
    }

    private GradientDrawable makePillBg(int fill, int stroke) {
        GradientDrawable d = new GradientDrawable();
        d.setCornerRadius(dp(20));
        d.setColor(fill);
        d.setStroke(dp(1), stroke);
        return d;
    }

    private static LinearLayout.LayoutParams wrapLp() {
        return new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private static final class IconView extends View {
        static final int ICON_CAMERA = 0;
        static final int ICON_FULLSCREEN = 1;
        static final int ICON_EYE = 2;

        private final int type;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Path path = new Path();
        private final RectF rect = new RectF();

        IconView(Context context, int type) {
            super(context);
            this.type = type;
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeCap(Paint.Cap.ROUND);
            paint.setStrokeJoin(Paint.Join.ROUND);
            paint.setColor(COLOR_TEXT);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            float w = getWidth();
            float h = getHeight();
            float s = Math.min(w, h) / 24f;
            paint.setStrokeWidth(1.65f * s);
            canvas.save();
            canvas.translate((w - 24f * s) * 0.5f, (h - 24f * s) * 0.5f);
            path.reset();
            if (type == ICON_CAMERA) {
                path.moveTo(4f * s, 8.5f * s);
                path.lineTo(7.5f * s, 8.5f * s);
                path.lineTo(9.2f * s, 6f * s);
                path.lineTo(14.8f * s, 6f * s);
                path.lineTo(16.5f * s, 8.5f * s);
                path.lineTo(20f * s, 8.5f * s);
                path.lineTo(20f * s, 18.5f * s);
                path.lineTo(4f * s, 18.5f * s);
                path.close();
                canvas.drawPath(path, paint);
                canvas.drawCircle(12f * s, 13.5f * s, 3.2f * s, paint);
            } else if (type == ICON_FULLSCREEN) {
                path.moveTo(5f * s, 9.5f * s);
                path.lineTo(5f * s, 5f * s);
                path.lineTo(9.5f * s, 5f * s);
                path.moveTo(14.5f * s, 5f * s);
                path.lineTo(19f * s, 5f * s);
                path.lineTo(19f * s, 9.5f * s);
                path.moveTo(19f * s, 14.5f * s);
                path.lineTo(19f * s, 19f * s);
                path.lineTo(14.5f * s, 19f * s);
                path.moveTo(9.5f * s, 19f * s);
                path.lineTo(5f * s, 19f * s);
                path.lineTo(5f * s, 14.5f * s);
                canvas.drawPath(path, paint);
            } else {
                path.moveTo(3.5f * s, 12f * s);
                path.quadTo(12f * s, 4.5f * s, 20.5f * s, 12f * s);
                path.quadTo(12f * s, 19.5f * s, 3.5f * s, 12f * s);
                canvas.drawPath(path, paint);
                rect.set(9.2f * s, 9.2f * s, 14.8f * s, 14.8f * s);
                canvas.drawOval(rect, paint);
            }
            canvas.restore();
        }
    }
}
