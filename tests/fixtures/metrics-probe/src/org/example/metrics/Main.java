package org.example.metrics;

import android.app.Activity;
import android.os.Bundle;
import android.widget.TextView;

/** The size of the application, next to the size of the screen that shows it. */
public final class Main extends Activity {
    private TextView text;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        text = new TextView(this);
        text.setTextSize(16);
        setContentView(text);
        show("created");
        text.postDelayed(() -> show("later"), 1500);
    }

    private void show(String when) {
        text.setText(Whole.say(when + ", activity", this) + "\n\n"
                + Whole.say(when + ", application", getApplicationContext()));
    }
}
