package io.github.typingcat.ffpr;

import android.content.Intent;
import android.content.res.Configuration;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.system.ErrnoException;
import android.system.Os;
import android.view.DisplayCutout;
import android.view.HapticFeedbackConstants;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.Toast;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.libsdl.app.SDLActivity;

/** Starts the program (src/device/android.rs) through SDL's own activity. */
public class MainActivity extends SDLActivity {
    /** What the program asks for (src/device/android.rs), counted from SDL's first free number. */
    private static final int CHOOSE = 1, OPEN = 2, COPIED = 3, SAVES_OUT = 4, SAVES_IN = 5, SHAKE = 6, SHARE = 7;
    /** What it is told. */
    static final int PICKED = 1, OPENED = 2, DONE = 3, KEEP_FREE = 4, OTHER = 5, TAP = 6;

    private final GameFiles files = new GameFiles(this);
    private final Saves saves = new Saves(this);
    private final OtherScreen other = new OtherScreen(this);

    static native void tell(int what, int a, int b);

    @Override
    protected boolean onUnhandledMessage(int command, Object param) {
        switch (command - COMMAND_USER) {
            case CHOOSE: files.choose((Integer) param == 1); return true;
            case OPEN: files.open((Integer) param); return true;
            case COPIED: files.copied(); return true;
            case SAVES_OUT: saves.ask(Saves.OUT); return true;
            case SAVES_IN: saves.ask(Saves.IN); return true;
            case SHAKE:
                getWindow().getDecorView().performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                return true;
            case SHARE: share(); return true;
            default: return false;
        }
    }

    /** The speed test's result (src/testing/speed.rs) as plain text, to an app the player picks. */
    private void share() {
        try {
            String all = new String(Files.readAllBytes(new File(getFilesDir(), "speed-ff6.txt").toPath()), StandardCharsets.UTF_8);
            Intent i = new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, all);
            startActivity(Intent.createChooser(i, "Speed test"));
        } catch (IOException | RuntimeException e) {
            Toast.makeText(this, "The result can't be shared.", Toast.LENGTH_LONG).show();
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        boolean ok = result == RESULT_OK;
        if (request == GameFiles.PICK) {
            files.picked(data, ok);
        } else if (request == Saves.OUT || request == Saves.IN) {
            saves.answered(request, ok && data != null ? data.getData() : null);
        }
    }

    @Override
    protected String[] getLibraries() {
        return new String[] {"SDL2", "ffpr_reimped"};
    }

    /** The program finds its folders by these; both belong to the app alone. */
    @Override
    protected void onCreate(Bundle saved) {
        File home = getFilesDir();
        set("FFPR_HOME", home.getPath());
        set("HOME", home.getPath());
        set("TMPDIR", getCacheDir().getPath());
        super.onCreate(saved);
        // The game has 60 pictures a second; on faster screens they would come unevenly.
        WindowManager.LayoutParams p = getWindow().getAttributes();
        p.preferredRefreshRate = 60;
        getWindow().setAttributes(p);
        if (!mBrokenLibraries) {
            getWindow().getDecorView().setOnApplyWindowInsetsListener((v, i) -> {
                keepFree(i);
                return v.onApplyWindowInsets(i);
            });
        }
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (!mBrokenLibraries) {
            other.start();
        }
    }

    /** (the game may have been moved to the other screen) */
    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        if (!mBrokenLibraries) {
            other.look();
        }
    }

    @Override
    protected void onStop() {
        if (!mBrokenLibraries) {
            other.stop();
        }
        super.onStop();
    }

    /** Tells the program what the camera and any visible system bars cover at each side, in dots. */
    private static void keepFree(WindowInsets i) {
        int l = 0, t = 0, r = 0, b = 0;
        if (Build.VERSION.SDK_INT >= 30) {
            android.graphics.Insets n = i.getInsets(WindowInsets.Type.displayCutout() | WindowInsets.Type.systemBars());
            l = n.left;
            t = n.top;
            r = n.right;
            b = n.bottom;
        } else if (Build.VERSION.SDK_INT >= 28 && i.getDisplayCutout() != null) {
            DisplayCutout c = i.getDisplayCutout();
            l = c.getSafeInsetLeft();
            t = c.getSafeInsetTop();
            r = c.getSafeInsetRight();
            b = c.getSafeInsetBottom();
        }
        tell(KEEP_FREE, l << 16 | t, r << 16 | b);
    }

    /** Test builds take options and FFPR_... switches: am start ... --es args "--play 6". */
    @Override
    protected String[] getArguments() {
        String args = BuildConfig.DEBUG ? getIntent().getStringExtra("args") : null;
        if (args == null) {
            return new String[0];
        }
        Bundle all = getIntent().getExtras();
        for (String k : all.keySet()) {
            if (k.startsWith("FFPR_")) {
                set(k, all.getString(k));
            }
        }
        return args.trim().split(" +");
    }

    /** The manifest says how the screen may turn. */
    @Override
    public void setOrientationBis(int w, int h, boolean resizable, String hint) {}

    /** The next start begins with a fresh program. */
    @Override
    protected void onDestroy() {
        boolean over = isFinishing();
        super.onDestroy();
        if (over) {
            Process.killProcess(Process.myPid());
        }
    }

    private static void set(String name, String value) {
        try {
            Os.setenv(name, value, true);
        } catch (ErrnoException e) {
            throw new IllegalStateException(e);
        }
    }
}
