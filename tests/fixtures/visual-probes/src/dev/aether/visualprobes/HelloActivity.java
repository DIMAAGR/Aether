package dev.aether.visualprobes;

import android.app.Activity;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.TextView;

public final class HelloActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        TextView greeting = new TextView(this);
        greeting.setGravity(Gravity.CENTER);
        greeting.setText("Hello, Android!");
        greeting.setTextSize(32);
        setContentView(greeting);
    }
}
