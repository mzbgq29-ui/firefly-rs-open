package com.firefly.viewer;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.os.Build;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;

final class AssetStore {
    interface Progress {
        void onProgress(int pct, String label);
    }

    private static final String[] FILES = {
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

    private AssetStore() {}

    static File ensureExtracted(Context ctx, Progress cb) throws IOException {
        File dir = new File(ctx.getFilesDir(), "assets");
        if (!dir.exists() && !dir.mkdirs()) {
            throw new IOException("无法创建目录 " + dir.getAbsolutePath());
        }
        String stamp = versionStamp(ctx);
        File marker = new File(dir, ".assets_stamp");
        boolean valid = marker.isFile() && stamp.equals(readSmall(marker));
        if (valid) {
            for (String name : FILES) {
                if (!new File(dir, name).isFile()) {
                    valid = false;
                    break;
                }
            }
        }
        if (valid) {
            cb.onProgress(88, "复用本地模型缓存");
            return dir;
        }
        byte[] buf = new byte[32768];
        for (int i = 0; i < FILES.length; i++) {
            String name = FILES[i];
            cb.onProgress((i + 1) * 85 / FILES.length, name);
            try (InputStream in = ctx.getAssets().open(name);
                 OutputStream out = new FileOutputStream(new File(dir, name))) {
                copyStream(in, out, buf);
            }
        }
        try (OutputStream out = new FileOutputStream(marker)) {
            out.write(stamp.getBytes(StandardCharsets.UTF_8));
        }
        return dir;
    }

    static void copyStream(InputStream in, OutputStream out, byte[] buf) throws IOException {
        int n;
        while ((n = in.read(buf)) > 0) {
            out.write(buf, 0, n);
        }
    }

    private static String versionStamp(Context ctx) {
        try {
            PackageInfo info = ctx.getPackageManager().getPackageInfo(ctx.getPackageName(), 0);
            long code = Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode;
            return info.versionName + "-" + code + "-" + info.lastUpdateTime;
        } catch (Exception e) {
            return "v1";
        }
    }

    private static String readSmall(File f) {
        try (FileInputStream in = new FileInputStream(f)) {
            byte[] data = new byte[(int) Math.min(256, f.length())];
            int n = in.read(data);
            return n > 0 ? new String(data, 0, n, StandardCharsets.UTF_8) : "";
        } catch (IOException e) {
            return "";
        }
    }
}
