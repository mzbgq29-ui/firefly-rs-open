package com.firefly.viewer;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.util.Locale;

final class HudView {
    interface Actions {
        void onCommand(String cmd);
        void onPhoto();
        void onFullscreen();
    }

    private static final String[] CAM_LABELS = {"全身", "半身", "面部", "背面"};
    private static final String[] FACE_LABELS = {"温柔", "笑眼", "害羞", "坚定", "惊讶", "放松"};
    private static final String[] LIGHT_LABELS = {"星穹展示厅", "匹诺康尼黄金时刻", "秘密基地萤火夜"};
    private static final String[] WIND_LABELS = {"静谧", "柔风", "夜风"};
    private static final String[] QUALITY_LABELS = {"自动", "Ultra", "High", "Medium", "Low"};
    private static final String[] VOWEL_LABELS = {
        "元音口型", "口型 · あ", "口型 · い", "口型 · う", "口型 · え", "口型 · お"
    };
    private static final int[][] LIGHT_SWATCHES = {
        {0xFF141233, 0xFF7488D6, 0xFFEDECFF},
        {0xFF4F1C4C, 0xFFD28558, 0xFFFEE4A6},
        {0xFF081333, 0xFF127070, 0xFF73FFD9}
    };

    private static final int COLOR_ICE = 0xFFADF9E7;
    private static final int COLOR_GOLD = 0xFFF6D89E;
    private static final int COLOR_TEXT = 0xFFEEF3FF;
    private static final int COLOR_MUTED = 0xFFC1C9DD;
    private static final int COLOR_DOT_OFF = 0xFF8290A6;

    private final Context ctx;
    private final Actions actions;
    final FrameLayout root;
    final FrameLayout glContainer;
    private final FrameLayout hudLayer;
    private final LinearLayout loadingOverlay;
    private final TextView loadingText;
    private final View loadingBarFill;

    private LinearLayout panelCard;
    private TextView foldChevron;
    private ScrollView panelScroll;
    private final TextView[] tabButtons = new TextView[3];
    private final View[] tabUnderlines = new View[3];
    private final LinearLayout[] tabPages = new LinearLayout[3];
    private final TextView[] camButtons = new TextView[4];
    private final TextView[] faceButtons = new TextView[6];
    private final LinearLayout[] lightButtons = new LinearLayout[3];
    private final TextView[] lightTexts = new TextView[3];
    private final TextView[] windButtons = new TextView[3];
    private final TextView[] qualityButtons = new TextView[5];
    private TextView pauseButton;
    private TextView vowelButton;
    private ToggleChip autoChip;
    private ToggleChip lookChip;
    private ToggleChip motesChip;
    private TextView gpuText;
    private TextView creditsHeader;
    private TextView creditsBody;
    private LinearLayout identityBlock;
    private TextView statusText;
    private View photoTool;
    private View screenTool;
    private View hideTool;

    private int activeTab = 0;
    private boolean folded = true;
    private boolean hudHidden = false;
    private boolean creditsOpen = false;

    HudView(Context ctx, Actions actions) {
        this.ctx = ctx;
        this.actions = actions;
        root = new FrameLayout(ctx);
        root.setBackgroundColor(0xFF0B1123);
        glContainer = new FrameLayout(ctx);
        root.addView(glContainer, matchLp());

        hudLayer = new FrameLayout(ctx);
        hudLayer.setAlpha(0f);
        final int pad = dp(14);
        hudLayer.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                int l, t, r, b;
                if (Build.VERSION.SDK_INT >= 30) {
                    android.graphics.Insets safe = insets.getInsets(
                            WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                    l = safe.left; t = safe.top; r = safe.right; b = safe.bottom;
                } else {
                    l = insets.getSystemWindowInsetLeft();
                    t = insets.getSystemWindowInsetTop();
                    r = insets.getSystemWindowInsetRight();
                    b = insets.getSystemWindowInsetBottom();
                }
                v.setPadding(l + pad, t + pad, r + pad, b + pad);
                return insets;
            }
        });
        root.addView(hudLayer, matchLp());

        buildIdentity();
        buildTools();
        buildPanel();

        loadingOverlay = new LinearLayout(ctx);
        loadingOverlay.setOrientation(LinearLayout.VERTICAL);
        loadingOverlay.setGravity(Gravity.CENTER);
        loadingOverlay.setPadding(dp(28), dp(28), dp(28), dp(28));
        loadingOverlay.setBackground(new GradientDrawable(
                GradientDrawable.Orientation.TOP_BOTTOM, new int[]{0xFF1F364B, 0xFF0B1021}));

        TextView glyph = text("✧", 54f, COLOR_ICE, 0f);
        glyph.setTypeface(Typeface.SERIF);
        glyph.setShadowLayer(24f, 0f, 0f, 0xCC7DFADD);
        loadingOverlay.addView(glyph, wrapLp());

        FrameLayout track = new FrameLayout(ctx);
        track.setBackgroundColor(0x28FFFFFF);
        LinearLayout.LayoutParams trackLp = new LinearLayout.LayoutParams(dp(220), dp(3));
        trackLp.topMargin = dp(18);
        loadingBarFill = new View(ctx);
        loadingBarFill.setBackgroundColor(COLOR_GOLD);
        track.addView(loadingBarFill, new FrameLayout.LayoutParams(dp(8), dp(3)));
        loadingOverlay.addView(track, trackLp);

        loadingText = text("00%  ·  正在准备流萤模型资源…", 12.5f, 0xFFE6EEFF, 0.12f);
        loadingText.setGravity(Gravity.CENTER);
        LinearLayout.LayoutParams msgLp = wrapLp();
        msgLp.topMargin = dp(14);
        loadingOverlay.addView(loadingText, msgLp);
        root.addView(loadingOverlay, matchLp());
    }

    private void buildIdentity() {
        identityBlock = col();
        TextView archive = text("✦ 星穹档案 · ASTRAL ARCHIVE", 11f, 0xFFEFE5CD, 0.18f);
        archive.setShadowLayer(8f, 0f, 2f, 0xCC080B20);
        identityBlock.addView(archive);

        TextView stars = text("✦ ✦ ✦ ✦ ✦", 10f, COLOR_GOLD, 0.16f);
        addWithTop(identityBlock, stars, wrapLp(), dp(8));

        TextView name = text("流萤", 30f, 0xFFF6F8FF, 0.14f);
        name.setTypeface(Typeface.SERIF, Typeface.BOLD);
        name.setShadowLayer(12f, 0f, 3f, 0xCC080B20);
        identityBlock.addView(name);

        TextView eng = text("FIREFLY", 10f, COLOR_ICE, 0.45f);
        eng.setTypeface(Typeface.SERIF);
        identityBlock.addView(eng);

        statusText = text("星穹展示厅  /  温柔", 11f, 0xFFE6EEFF, 0.08f);
        statusText.setShadowLayer(6f, 0f, 1f, 0xCC080B20);
        addWithTop(identityBlock, statusText, wrapLp(), dp(6));

        TextView rights = text(
                "非商业渲染研究 · Rust 原生 OpenGL ES 3.0\n模型版权 © miHoYo · 模型编辑 神帝宇 · 模之屋官方发布",
                9.5f, 0xD8EEF4FF, 0f);
        rights.setLineSpacing(dp(2), 1f);
        rights.setShadowLayer(6f, 0f, 1f, 0xCC080B20);
        addWithTop(identityBlock, rights, wrapLp(), dp(8));

        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.gravity = Gravity.BOTTOM | Gravity.START;
        lp.rightMargin = dp(160);
        hudLayer.addView(identityBlock, lp);
    }

    private void buildTools() {
        LinearLayout tools = row(Gravity.CENTER_VERTICAL);
        photoTool = circleTool(IconView.CAMERA, "拍照保存", new View.OnClickListener() {
            @Override public void onClick(View v) { actions.onPhoto(); }
        });
        screenTool = circleTool(IconView.FULLSCREEN, "全屏切换", new View.OnClickListener() {
            @Override public void onClick(View v) { actions.onFullscreen(); }
        });
        hideTool = circleTool(IconView.EYE, "纯净模式", new View.OnClickListener() {
            @Override public void onClick(View v) { togglePureMode(); }
        });
        LinearLayout.LayoutParams gap = new LinearLayout.LayoutParams(dp(44), dp(44));
        gap.rightMargin = dp(8);
        tools.addView(photoTool, gap);
        tools.addView(screenTool, gap);
        tools.addView(hideTool, new LinearLayout.LayoutParams(dp(44), dp(44)));
        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.gravity = Gravity.BOTTOM | Gravity.END;
        hudLayer.addView(tools, lp);
    }

    private void buildPanel() {
        panelCard = col();
        GradientDrawable bg = new GradientDrawable(
                GradientDrawable.Orientation.TL_BR, new int[]{0xDE18273E, 0xE60B1025});
        float rl = dp(18), rs = dp(4);
        bg.setCornerRadii(new float[]{rl, rl, rs, rs, rl, rl, rs, rs});
        bg.setStroke(dp(1), 0x45B5DBE3);
        panelCard.setBackground(bg);
        panelCard.setClickable(true);

        LinearLayout header = row(Gravity.CENTER_VERTICAL);
        header.setPadding(dp(14), dp(9), dp(14), dp(9));
        header.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                folded = !folded;
                updatePanelFold();
            }
        });
        header.addView(text("✧", 20f, COLOR_GOLD, 0f));
        LinearLayout.LayoutParams tLp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        tLp.leftMargin = dp(8); tLp.rightMargin = dp(10);
        header.addView(text("观赏设置", 14f, COLOR_GOLD, 0.18f), tLp);
        foldChevron = text("▾", 14f, 0xFFE4E1DB, 0f);
        header.addView(foldChevron);
        panelCard.addView(header, matchWrapLp());

        panelScroll = new ScrollView(ctx);
        panelScroll.setVerticalScrollBarEnabled(false);
        LinearLayout body = col();
        body.setPadding(dp(14), dp(2), dp(14), dp(14));

        LinearLayout nav = row(Gravity.CENTER_VERTICAL);
        String[] tabs = {"镜头", "神情", "舞台"};
        for (int i = 0; i < 3; i++) {
            final int idx = i;
            LinearLayout wrap = col();
            wrap.setGravity(Gravity.CENTER_HORIZONTAL);
            wrap.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) { activeTab = idx; updateTabs(); }
            });
            TextView tv = text(tabs[i], 13.5f, COLOR_MUTED, 0.2f);
            tv.setGravity(Gravity.CENTER);
            tv.setPadding(dp(4), dp(6), dp(4), dp(7));
            wrap.addView(tv, matchWrapLp());
            View bar = new View(ctx);
            wrap.addView(bar, new LinearLayout.LayoutParams(dp(44), dp(2)));
            tabButtons[i] = tv;
            tabUnderlines[i] = bar;
            nav.addView(wrap, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        }
        body.addView(nav, matchWrapLp());
        View div = new View(ctx);
        div.setBackgroundColor(0x2EC2E2FF);
        body.addView(div, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)));

        tabPages[0] = buildCameraTab();
        tabPages[1] = buildFaceTab();
        tabPages[2] = buildStageTab();
        for (LinearLayout p : tabPages) {
            body.addView(p);
        }
        buildCredits(body);

        panelScroll.addView(body, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        panelCard.addView(panelScroll, matchWrapLp());
        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.gravity = Gravity.TOP | Gravity.END;
        hudLayer.addView(panelCard, lp);
        updateTabs();
        updatePanelFold();
    }

    private LinearLayout buildCameraTab() {
        LinearLayout page = col();
        page.addView(sectionTitle("取景"));
        addCmdGrid(page, CAM_LABELS, "cam", camButtons, 2, dp(40), 13.5f);
        LinearLayout footer = gridRow(dp(12));
        TextView resetBtn = cmdButton("↺  重置", "reset", dp(38), 13f);
        resetBtn.setBackground(pillBg(0x14BBDEF3, 0x66C5DCE4));
        addGridItem(footer, resetBtn, dp(7));
        pauseButton = cmdButton("Ⅱ  暂停", "pause", dp(38), 13f);
        pauseButton.setBackground(pillBg(0xFFECE3CF, 0xFFECE3CF));
        pauseButton.setTextColor(0xFF212638);
        addGridItem(footer, pauseButton, 0);
        page.addView(footer);
        return page;
    }

    private LinearLayout buildFaceTab() {
        LinearLayout page = col();
        page.addView(sectionTitle("神情"));
        addCmdGrid(page, FACE_LABELS, "face", faceButtons, 3, dp(36), 13f);
        page.addView(sectionTitle("细节"));
        LinearLayout r1 = gridRow(0);
        addGridItem(r1, cmdButton("立即眨眼", "blink", dp(36), 12.5f), dp(7));
        vowelButton = cmdButton("元音口型", "vowel", dp(36), 12.5f);
        addGridItem(r1, vowelButton, 0);
        page.addView(r1);
        LinearLayout r2 = gridRow(dp(7));
        autoChip = toggleChip("自动眨眼", "auto");
        lookChip = toggleChip("视线跟随", "look");
        addGridItem(r2, autoChip.root, dp(7));
        addGridItem(r2, lookChip.root, 0);
        page.addView(r2);
        return page;
    }

    private LinearLayout buildStageTab() {
        LinearLayout page = col();
        page.addView(sectionTitle("灯光"));
        for (int i = 0; i < 3; i++) {
            LinearLayout r = row(Gravity.CENTER_VERTICAL);
            r.setPadding(dp(10), dp(7), dp(10), dp(7));
            r.setMinimumHeight(dp(38));
            r.setBackground(btnBg(false));
            bindCmd(r, "light" + i);
            View sw = new View(ctx);
            GradientDrawable sd = new GradientDrawable(GradientDrawable.Orientation.TL_BR, LIGHT_SWATCHES[i]);
            sd.setCornerRadius(dp(3));
            sw.setBackground(sd);
            LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(dp(36), dp(18));
            slp.rightMargin = dp(11);
            r.addView(sw, slp);
            TextView lbl = text(LIGHT_LABELS[i], 12.5f, COLOR_TEXT, 0f);
            r.addView(lbl);
            lightButtons[i] = r;
            lightTexts[i] = lbl;
            addWithTop(page, r, matchWrapLp(), i > 0 ? dp(6) : 0);
        }
        page.addView(sectionTitle("微风"));
        addCmdGrid(page, WIND_LABELS, "wind", windButtons, 3, dp(35), 13f);
        page.addView(sectionTitle("画质"));
        qualityButtons[0] = cmdButton(QUALITY_LABELS[0], "quality0", dp(34), 12.5f);
        page.addView(qualityButtons[0], matchWrapLp());
        LinearLayout qr = gridRow(dp(6));
        for (int i = 1; i < 5; i++) {
            qualityButtons[i] = cmdButton(QUALITY_LABELS[i], "quality" + i, dp(33), 11f);
            addGridItem(qr, qualityButtons[i], i < 4 ? dp(5) : 0);
        }
        page.addView(qr);
        motesChip = toggleChip("萤火微粒", "motes");
        addWithTop(page, motesChip.root, matchWrapLp(), dp(10));
        gpuText = text("OpenGL ES 3.0 原生管线初始化中…", 10.5f, COLOR_MUTED, 0f);
        gpuText.setGravity(Gravity.CENTER);
        addWithTop(page, gpuText, matchWrapLp(), dp(8));
        return page;
    }

    private void buildCredits(LinearLayout parent) {
        View sep = new View(ctx);
        sep.setBackgroundColor(0x3DB5DBE3);
        addWithTop(parent, sep, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)), dp(12));
        creditsHeader = text("▸ 版权与借物表", 11.5f, 0xFFE5D9C1, 0f);
        creditsHeader.setPadding(0, dp(9), 0, dp(4));
        creditsHeader.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                creditsOpen = !creditsOpen;
                creditsHeader.setText(creditsOpen ? "▾ 版权与借物表" : "▸ 版权与借物表");
                creditsBody.setVisibility(creditsOpen ? View.VISIBLE : View.GONE);
                adjustPanelHeight();
            }
        });
        parent.addView(creditsHeader);
        creditsBody = text(
                "《崩坏：星穹铁道》流萤 3.0\n"
                        + "角色模型及贴图 © miHoYo / HoYoverse\n"
                        + "发布 · 模之屋《崩坏：星穹铁道》官方\n"
                        + "模型编辑 · 神帝宇\n"
                        + "渲染与待机 · firefly-rs (纯 Rust OpenGL ES 3.0)\n"
                        + "架构参考 · Robin in C (Apache-2.0)\n\n"
                        + "仅供非商业同人学习与实时渲染技术展示。",
                11f, 0xFFCEDBEA, 0f);
        creditsBody.setLineSpacing(dp(2), 1f);
        creditsBody.setPadding(0, dp(4), 0, dp(2));
        creditsBody.setVisibility(View.GONE);
        parent.addView(creditsBody);
    }

    void updateLoading(int pct, String label) {
        ViewGroup.LayoutParams lp = loadingBarFill.getLayoutParams();
        lp.width = Math.max(dp(6), dp(220) * pct / 100);
        loadingBarFill.setLayoutParams(lp);
        loadingText.setText(String.format(Locale.US, "%02d%%  ·  %s", pct, label));
    }

    void showReady() {
        updateLoading(100, "就绪");
        loadingOverlay.animate().alpha(0f).setDuration(360).withEndAction(new Runnable() {
            @Override public void run() { loadingOverlay.setVisibility(View.GONE); }
        }).start();
        hudLayer.animate().alpha(1f).setDuration(420).start();
    }

    void showError(String message) {
        loadingOverlay.setVisibility(View.VISIBLE);
        loadingOverlay.setAlpha(1f);
        loadingText.setText("渲染初始化失败\n" + message);
        loadingText.setLetterSpacing(0.02f);
    }

    void updatePanelFold() {
        panelScroll.setVisibility(folded ? View.GONE : View.VISIBLE);
        foldChevron.setText(folded ? "▾" : "▴");
        FrameLayout.LayoutParams lp = (FrameLayout.LayoutParams) panelCard.getLayoutParams();
        lp.width = folded
                ? ViewGroup.LayoutParams.WRAP_CONTENT
                : Math.min(dp(286), ctx.getResources().getDisplayMetrics().widthPixels - dp(28));
        lp.height = ViewGroup.LayoutParams.WRAP_CONTENT;
        panelCard.setLayoutParams(lp);
        adjustPanelHeight();
    }

    void applyState(String state) {
        String[] p = state.split("\\|", -1);
        if (p.length < 11) {
            return;
        }
        int preset = parseInt(p[0], 0), light = parseInt(p[1], 0), face = parseInt(p[2], 0);
        int breeze = parseInt(p[3], 1), tier = parseInt(p[4], 0), vowel = parseInt(p[5], 0);
        setSelected(camButtons, preset);
        setSelected(faceButtons, face);
        for (int i = 0; i < lightButtons.length; i++) {
            boolean on = i == light;
            lightButtons[i].setBackground(btnBg(on));
            lightTexts[i].setTextColor(on ? COLOR_ICE : COLOR_TEXT);
        }
        setSelected(windButtons, breeze);
        setSelected(qualityButtons, tier);
        vowelButton.setText(VOWEL_LABELS[clamp(vowel, VOWEL_LABELS.length - 1)]);
        styleSelect(vowelButton, vowel != 0);
        autoChip.setActive("1".equals(p[7]));
        lookChip.setActive("1".equals(p[6]));
        motesChip.setActive("1".equals(p[8]));
        pauseButton.setText("1".equals(p[9]) ? "▶  继续" : "Ⅱ  暂停");
        statusText.setText(LIGHT_LABELS[clamp(light, LIGHT_LABELS.length - 1)]
                + "  /  " + FACE_LABELS[clamp(face, FACE_LABELS.length - 1)]);
        gpuText.setText(p[10] + " · GLES 3.0");
    }

    private void updateTabs() {
        for (int i = 0; i < 3; i++) {
            boolean on = i == activeTab;
            tabButtons[i].setTextColor(on ? COLOR_ICE : COLOR_MUTED);
            tabUnderlines[i].setBackgroundColor(on ? COLOR_ICE : 0x00000000);
            tabPages[i].setVisibility(on ? View.VISIBLE : View.GONE);
        }
        adjustPanelHeight();
    }

    private void adjustPanelHeight() {
        if (folded) {
            return;
        }
        ViewGroup.LayoutParams slp = panelScroll.getLayoutParams();
        slp.height = ViewGroup.LayoutParams.WRAP_CONTENT;
        panelScroll.setLayoutParams(slp);
        final int maxH = (int) (ctx.getResources().getDisplayMetrics().heightPixels * 0.66f);
        panelCard.post(new Runnable() {
            @Override public void run() {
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
            Toast.makeText(ctx, "纯净模式：点击右下角眼睛恢复界面", Toast.LENGTH_SHORT).show();
        }
    }

    private void addCmdGrid(
            LinearLayout page, String[] labels, String prefix, TextView[] out,
            int cols, int minH, float sp) {
        int rows = (labels.length + cols - 1) / cols;
        for (int r = 0; r < rows; r++) {
            LinearLayout line = gridRow(r > 0 ? dp(7) : 0);
            for (int c = 0; c < cols; c++) {
                int idx = r * cols + c;
                if (idx >= labels.length) {
                    break;
                }
                out[idx] = cmdButton(labels[idx], prefix + idx, minH, sp);
                addGridItem(line, out[idx], c < cols - 1 ? dp(7) : 0);
            }
            page.addView(line);
        }
    }

    private TextView cmdButton(String label, String cmd, int minH, float sp) {
        TextView b = text(label, sp, COLOR_TEXT, 0f);
        b.setGravity(Gravity.CENTER);
        b.setMinimumHeight(minH);
        b.setPadding(dp(6), dp(6), dp(6), dp(6));
        b.setBackground(btnBg(false));
        bindCmd(b, cmd);
        return b;
    }

    private ToggleChip toggleChip(String label, String cmd) {
        LinearLayout box = row(Gravity.CENTER);
        box.setMinimumHeight(dp(36));
        box.setPadding(dp(8), dp(6), dp(8), dp(6));
        box.setBackground(btnBg(false));
        bindCmd(box, cmd);
        TextView tv = text(label, 12.5f, COLOR_TEXT, 0f);
        box.addView(tv);
        View dot = new View(ctx);
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(dp(6), dp(6));
        dlp.leftMargin = dp(7);
        box.addView(dot, dlp);
        return new ToggleChip(box, tv, dot);
    }

    private View circleTool(int type, String desc, View.OnClickListener l) {
        IconView v = new IconView(ctx, type);
        v.setContentDescription(desc);
        GradientDrawable bg = new GradientDrawable(
                GradientDrawable.Orientation.TL_BR, new int[]{0xDD18273E, 0xE20B1025});
        bg.setShape(GradientDrawable.OVAL);
        bg.setStroke(dp(1), 0x4DB5DBE3);
        v.setBackground(bg);
        v.setOnClickListener(l);
        return v;
    }

    private void bindCmd(View v, final String cmd) {
        v.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) { actions.onCommand(cmd); }
        });
    }

    private void setSelected(TextView[] arr, int active) {
        for (int i = 0; i < arr.length; i++) {
            styleSelect(arr[i], i == active);
        }
    }

    private void styleSelect(TextView btn, boolean on) {
        btn.setBackground(btnBg(on));
        btn.setTextColor(on ? COLOR_ICE : COLOR_TEXT);
    }

    private TextView sectionTitle(String t) {
        TextView tv = text("◆  " + t, 11.5f, 0xFFADC0DB, 0.16f);
        LinearLayout.LayoutParams lp = wrapLp();
        lp.topMargin = dp(13);
        lp.bottomMargin = dp(7);
        tv.setLayoutParams(lp);
        return tv;
    }

    private TextView text(String s, float sp, int color, float letterSpacing) {
        TextView tv = new TextView(ctx);
        tv.setText(s);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        tv.setTextColor(color);
        if (letterSpacing != 0f) {
            tv.setLetterSpacing(letterSpacing);
        }
        return tv;
    }

    private LinearLayout col() {
        LinearLayout l = new LinearLayout(ctx);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    private LinearLayout row(int gravity) {
        LinearLayout l = new LinearLayout(ctx);
        l.setOrientation(LinearLayout.HORIZONTAL);
        l.setGravity(gravity);
        return l;
    }

    private LinearLayout gridRow(int topMarginPx) {
        LinearLayout r = row(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams lp = matchWrapLp();
        lp.topMargin = topMarginPx;
        r.setLayoutParams(lp);
        return r;
    }

    private static void addGridItem(LinearLayout row, View child, int rightMarginPx) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        lp.rightMargin = rightMarginPx;
        row.addView(child, lp);
    }

    private static void addWithTop(LinearLayout parent, View child, LinearLayout.LayoutParams lp, int topPx) {
        lp.topMargin = topPx;
        parent.addView(child, lp);
    }

    private GradientDrawable btnBg(boolean active) {
        GradientDrawable d = new GradientDrawable();
        d.setCornerRadius(dp(5));
        d.setColor(active ? 0x2E78FFE3 : 0x18BBDEF3);
        d.setStroke(dp(1), active ? 0x9089F1DA : 0x00000000);
        return d;
    }

    private GradientDrawable pillBg(int fill, int stroke) {
        GradientDrawable d = new GradientDrawable();
        d.setCornerRadius(dp(20));
        d.setColor(fill);
        d.setStroke(dp(1), stroke);
        return d;
    }

    private int dp(float v) {
        return Math.round(v * ctx.getResources().getDisplayMetrics().density);
    }

    private static int clamp(int v, int max) {
        return Math.max(0, Math.min(max, v));
    }

    private static int parseInt(String s, int fallback) {
        try { return Integer.parseInt(s); } catch (NumberFormatException e) { return fallback; }
    }

    private static FrameLayout.LayoutParams matchLp() {
        return new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
    }

    private static LinearLayout.LayoutParams matchWrapLp() {
        return new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    private static LinearLayout.LayoutParams wrapLp() {
        return new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    private final class ToggleChip {
        final LinearLayout root;
        final TextView label;
        final View dot;

        ToggleChip(LinearLayout root, TextView label, View dot) {
            this.root = root; this.label = label; this.dot = dot;
        }

        void setActive(boolean on) {
            root.setBackground(btnBg(on));
            label.setTextColor(on ? COLOR_ICE : COLOR_TEXT);
            GradientDrawable d = new GradientDrawable();
            d.setShape(GradientDrawable.OVAL);
            d.setColor(on ? COLOR_ICE : COLOR_DOT_OFF);
            dot.setBackground(d);
        }
    }

    private static final class IconView extends View {
        static final int CAMERA = 0, FULLSCREEN = 1, EYE = 2;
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
            float w = getWidth(), h = getHeight(), s = Math.min(w, h) / 24f;
            paint.setStrokeWidth(1.65f * s);
            canvas.save();
            canvas.translate((w - 24f * s) * 0.5f, (h - 24f * s) * 0.5f);
            path.reset();
            if (type == CAMERA) {
                path.moveTo(4f * s, 8.5f * s); path.lineTo(7.5f * s, 8.5f * s);
                path.lineTo(9.2f * s, 6f * s); path.lineTo(14.8f * s, 6f * s);
                path.lineTo(16.5f * s, 8.5f * s); path.lineTo(20f * s, 8.5f * s);
                path.lineTo(20f * s, 18.5f * s); path.lineTo(4f * s, 18.5f * s);
                path.close();
                canvas.drawPath(path, paint);
                canvas.drawCircle(12f * s, 13.5f * s, 3.2f * s, paint);
            } else if (type == FULLSCREEN) {
                path.moveTo(5f * s, 9.5f * s); path.lineTo(5f * s, 5f * s); path.lineTo(9.5f * s, 5f * s);
                path.moveTo(14.5f * s, 5f * s); path.lineTo(19f * s, 5f * s); path.lineTo(19f * s, 9.5f * s);
                path.moveTo(19f * s, 14.5f * s); path.lineTo(19f * s, 19f * s); path.lineTo(14.5f * s, 19f * s);
                path.moveTo(9.5f * s, 19f * s); path.lineTo(5f * s, 19f * s); path.lineTo(5f * s, 14.5f * s);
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
