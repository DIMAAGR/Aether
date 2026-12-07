package dev.aether.visualprobes;

import android.app.Activity;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.EditText;
import android.widget.LinearLayout;

public final class InputActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout fields = new LinearLayout(this);
        fields.setOrientation(LinearLayout.VERTICAL);
        fields.setGravity(Gravity.CENTER);
        EditText greeting = new EditText(this);
        greeting.setId(1);
        greeting.setSingleLine();
        greeting.setContentDescription("Greeting");
        greeting.setText("Olá 世界");
        EditText notes = new EditText(this);
        notes.setId(2);
        notes.setSingleLine();
        notes.setContentDescription("Notes");
        notes.setHint("Notes");
        fields.addView(greeting, -1, -2);
        fields.addView(notes, -1, -2);
        setContentView(fields);
    }
}
