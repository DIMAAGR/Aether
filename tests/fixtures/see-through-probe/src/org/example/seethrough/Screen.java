package org.example.seethrough;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.os.Bundle;
import android.util.Log;
import android.view.Gravity;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

/** A panel that names itself, opens the others and tells its lifecycle. */
abstract class Screen extends Activity {
    abstract int color();

    /** The part of the height that the panel takes. */
    abstract float part();

    private String name() {
        return getClass().getSimpleName();
    }

    private void say(String what) {
        Log.i("SeeThrough", name() + " " + what);
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        say("create");
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setBackgroundColor(color());
        TextView title = new TextView(this);
        title.setText(name());
        title.setTextColor(Color.BLACK);
        title.setTextSize(32);
        panel.addView(title);
        for (Class<?> other : new Class<?>[] {Clear.class, Platform.class, Solid.class}) {
            Button open = new Button(this);
            open.setText("Open " + other.getSimpleName());
            open.setOnClickListener(view -> startActivity(new Intent(this, other)));
            panel.addView(open);
        }
        FrameLayout all = new FrameLayout(this);
        int height = (int) (getResources().getDisplayMetrics().heightPixels * part());
        all.addView(panel, new FrameLayout.LayoutParams(-1, height, Gravity.BOTTOM));
        setContentView(all);
    }

    @Override
    protected void onResume() {
        super.onResume();
        say("resume");
    }

    @Override
    protected void onPause() {
        super.onPause();
        say("pause");
    }

    @Override
    protected void onStop() {
        super.onStop();
        say("stop");
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        say("destroy");
    }
}
