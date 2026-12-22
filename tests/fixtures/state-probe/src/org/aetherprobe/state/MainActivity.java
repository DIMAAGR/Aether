package org.aetherprobe.state;

import android.app.Activity;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.util.Log;
import android.view.Gravity;
import android.widget.TextView;

// Counts its own openings in private data. The number says which data the
// session received: 1 for a new environment, one more for a reused one.
public final class MainActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        SharedPreferences data = getSharedPreferences("state", MODE_PRIVATE);
        int launches = data.getInt("launches", 0) + 1;
        boolean stored = data.edit().putInt("launches", launches).commit();
        String result = "launches=" + launches + " stored=" + stored;
        Log.i("AetherStateProbe", result);
        TextView view = new TextView(this);
        view.setGravity(Gravity.CENTER);
        view.setText(result);
        view.setTextSize(24);
        setContentView(view);
    }
}
