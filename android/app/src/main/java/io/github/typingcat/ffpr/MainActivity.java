package io.github.typingcat.ffpr;

import android.os.Bundle;
import android.os.Process;
import android.system.ErrnoException;
import android.system.Os;
import java.io.File;
import org.libsdl.app.SDLActivity;

/** Starts the program (src/android.rs) through SDL's own activity. */
public class MainActivity extends SDLActivity {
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
