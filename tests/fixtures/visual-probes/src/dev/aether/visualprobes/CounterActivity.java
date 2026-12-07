package dev.aether.visualprobes;

import android.app.Activity;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

public final class CounterActivity extends Activity {
    private int count;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        count = state == null ? 0 : state.getInt("count");
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setGravity(Gravity.CENTER);
        TextView value = new TextView(this);
        value.setTextSize(32);
        value.setText("Count: " + count);
        Button increment = new Button(this);
        increment.setText("Increment");
        increment.setOnClickListener(button -> value.setText("Count: " + ++count));
        panel.addView(value);
        panel.addView(increment);
        setContentView(panel);
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putInt("count", count);
    }
}
