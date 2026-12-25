package com.firefly.viewer;

import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

final class PhotoExporter {
    interface Done {
        void onDone(String message);
    }

    private PhotoExporter() {}

    static void saveToGallery(final Context ctx, final File tmp, final Done cb) {
        new Thread(new Runnable() {
            @Override
            public void run() {
                String stamp = new SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(new Date());
                String fileName = "Firefly_" + stamp + ".png";
                String msg;
                byte[] buf = new byte[32768];
                try {
                    if (Build.VERSION.SDK_INT >= 29) {
                        ContentValues cv = new ContentValues();
                        cv.put(MediaStore.Images.Media.DISPLAY_NAME, fileName);
                        cv.put(MediaStore.Images.Media.MIME_TYPE, "image/png");
                        cv.put(
                                MediaStore.Images.Media.RELATIVE_PATH,
                                Environment.DIRECTORY_PICTURES + "/Firefly");
                        cv.put(MediaStore.Images.Media.IS_PENDING, 1);
                        ContentResolver cr = ctx.getContentResolver();
                        Uri uri = cr.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, cv);
                        if (uri == null) {
                            throw new IOException("MediaStore 写入失败");
                        }
                        try (InputStream in = new FileInputStream(tmp);
                             OutputStream out = cr.openOutputStream(uri)) {
                            if (out == null) {
                                throw new IOException("无法打开输出流");
                            }
                            AssetStore.copyStream(in, out, buf);
                        }
                        cv.clear();
                        cv.put(MediaStore.Images.Media.IS_PENDING, 0);
                        cr.update(uri, cv, null, null);
                        msg = "已保存到相册 Pictures/Firefly/" + fileName;
                    } else {
                        File dir = ctx.getExternalFilesDir(Environment.DIRECTORY_PICTURES);
                        if (dir == null) {
                            dir = ctx.getFilesDir();
                        }
                        File dst = new File(dir, fileName);
                        try (InputStream in = new FileInputStream(tmp);
                             OutputStream out = new FileOutputStream(dst)) {
                            AssetStore.copyStream(in, out, buf);
                        }
                        msg = "已保存：" + dst.getAbsolutePath();
                    }
                } catch (Exception e) {
                    msg = "保存相册失败：" + e.getMessage();
                }
                cb.onDone(msg);
            }
        }, "FireflyPhoto").start();
    }
}
