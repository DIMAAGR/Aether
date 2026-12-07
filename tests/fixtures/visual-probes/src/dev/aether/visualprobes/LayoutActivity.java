package dev.aether.visualprobes;

import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

public final class LayoutActivity extends Activity {
    private int dp(int size) {
        return Math.round(size * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        TextView title = new TextView(this);
        title.setText("Layout Probe");
        title.setTextSize(26);
        title.setPadding(dp(16), dp(12), dp(16), dp(12));
        page.addView(title);
        ScrollView scroll = new ScrollView(this);
        scroll.setId(1);
        scroll.setClipToPadding(true);
        scroll.setPadding(dp(16), dp(8), dp(16), dp(8));
        LinearLayout rows = new LinearLayout(this);
        rows.setOrientation(LinearLayout.VERTICAL);
        for (int i = 1; i <= 24; i++) {
            TextView row = new TextView(this);
            row.setText("Row " + i);
            row.setTextSize(20);
            row.setMinimumHeight(dp(64));
            rows.addView(row, -1, -2);
            View divider = new View(this);
            divider.setBackgroundColor(0xffcccccc);
            rows.addView(divider, -1, dp(1));
        }
        scroll.addView(rows);
        page.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(page);
    }
}
