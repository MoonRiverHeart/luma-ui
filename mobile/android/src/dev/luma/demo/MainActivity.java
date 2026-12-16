package dev.luma.demo;

import android.app.Activity;
import android.os.Bundle;
import android.widget.FrameLayout;

public final class MainActivity extends Activity {
    private LumaView surface;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        FrameLayout root = new FrameLayout(this);
        surface = new LumaView(this);
        root.addView(surface);
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                         insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
        setContentView(root);
    }

    @Override protected void onStop() {
        surface.suspend();
        super.onStop();
    }

    @Override protected void onStart() {
        super.onStart();
        surface.invalidate();
    }
}
