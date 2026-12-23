package org.example.callee;

import android.app.Activity;
import android.os.Bundle;
import android.widget.TextView;

public final class CalleeActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        OpenService.say("activity");
        TextView text = new TextView(this);
        text.setText("Callee");
        setContentView(text);
    }
}
