package io.github.typingcat.ffpr;

import android.app.Activity;
import android.app.Presentation;
import android.content.Context;
import android.graphics.Color;
import android.hardware.display.DisplayManager;
import android.os.Handler;
import android.os.Looper;
import android.view.Display;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowManager;
import android.widget.FrameLayout;

/** A second screen of the device: the game's 2nd display goes there (src/device/android.rs draws it). */
final class OtherScreen implements DisplayManager.DisplayListener {
    private final Activity app;
    private Presentation page;
    private boolean started;

    OtherScreen(Activity app) {
        this.app = app;
    }

    /** What to draw on, or null when it is gone; the old one isn't used once this returns. */
    static native void surface(Surface s);

    void start() {
        started = true;
        screens().registerDisplayListener(this, new Handler(Looper.getMainLooper()));
        look();
    }

    void stop() {
        started = false;
        screens().unregisterDisplayListener(this);
        close();
    }

    private DisplayManager screens() {
        return (DisplayManager) app.getSystemService(Context.DISPLAY_SERVICE);
    }

    private void close() {
        if (page != null) {
            page.dismiss();
            page = null;
        }
    }

    /** Opens the page on a screen that isn't the one the game is on. */
    @SuppressWarnings("deprecation")
    void look() {
        if (!started) {
            return;
        }
        int own = app.getWindowManager().getDefaultDisplay().getDisplayId();
        Display other = null;
        for (Display d : screens().getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION)) {
            if (d.getDisplayId() != own && d.isValid() && d.getState() != Display.STATE_OFF) {
                other = d;
                break;
            }
        }
        if (page != null && page.isShowing() && other != null && page.getDisplay().getDisplayId() == other.getDisplayId()) {
            return;
        }
        close();
        if (other != null) {
            try {
                page = open(other);
            } catch (WindowManager.InvalidDisplayException e) {
                page = null; // (it went away just now)
            }
        }
        MainActivity.tell(MainActivity.OTHER, page != null ? 1 : 0, 0);
    }

    @SuppressWarnings("deprecation")
    private Presentation open(Display d) {
        Presentation p = new Presentation(app, d);
        // Touching it leaves the pad's buttons with the game.
        p.getWindow().addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_FULLSCREEN
                | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS | WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        SurfaceView v = new SurfaceView(p.getContext());
        v.getHolder().addCallback(new SurfaceHolder.Callback() {
            @Override
            public void surfaceCreated(SurfaceHolder h) {}

            @Override
            public void surfaceChanged(SurfaceHolder h, int format, int w, int height) {
                surface(h.getSurface());
            }

            @Override
            public void surfaceDestroyed(SurfaceHolder h) {
                surface(null);
            }
        });
        v.setOnTouchListener((view, e) -> {
            if (e.getActionMasked() == MotionEvent.ACTION_DOWN && view.getWidth() > 0 && view.getHeight() > 0) {
                int x = Math.max(0, Math.min(639, (int) (e.getX() * 640 / view.getWidth())));
                int y = Math.max(0, Math.min(479, (int) (e.getY() * 480 / view.getHeight())));
                MainActivity.tell(MainActivity.TAP, x, y);
            }
            return true;
        });
        // 4:3 in the middle, black around it.
        FrameLayout all = new FrameLayout(p.getContext()) {
            @Override
            protected void onMeasure(int w, int h) {
                int sw = MeasureSpec.getSize(w), sh = MeasureSpec.getSize(h);
                int fw = Math.min(sw, sh * 4 / 3);
                v.getLayoutParams().width = fw;
                v.getLayoutParams().height = fw * 3 / 4;
                super.onMeasure(w, h);
            }
        };
        all.setBackgroundColor(Color.BLACK);
        all.addView(v, new FrameLayout.LayoutParams(1, 1, Gravity.CENTER));
        all.setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        p.setContentView(all);
        p.setCancelable(false);
        // Android closes it by itself when that screen changes its size.
        p.setOnDismissListener(gone -> {
            if (page == gone) {
                page = null;
                look();
            }
        });
        p.show();
        return p;
    }

    @Override
    public void onDisplayAdded(int id) {
        look();
    }

    @Override
    public void onDisplayRemoved(int id) {
        if (page != null && page.getDisplay().getDisplayId() == id) {
            close();
        }
        look();
    }

    @Override
    public void onDisplayChanged(int id) {
        look();
    }
}
