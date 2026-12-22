package org.example.text;

import android.app.Activity;
import android.graphics.Typeface;
import android.os.Bundle;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Still text in several scripts, families and styles. Nothing moves, so two pictures compare. */
public final class TextActivity extends Activity {
    private static final String[] LINES = {
        "Latin A\u00e7\u00e3o \u0141\u00f3d\u017a fi 0123",
        "Greek \u03a9\u03bc\u03ad\u03b3\u03b1 Cyrillic \u0416\u0438\u0437\u043d\u044c",
        "Han \u4e2d\u6587\u6f22\u5b57 Kana \u304b\u306a\u30ab\u30ca",
        "Hangul \ud55c\uad6d\uc5b4",
        "Arabic \u0627\u0644\u0639\u0631\u0628\u064a\u0629 Hebrew \u05e2\u05d1\u05e8\u05d9\u05ea",
        "Devanagari \u0939\u093f\u0928\u094d\u0926\u0940 Tamil \u0ba4\u0bae\u0bbf\u0bb4\u0bcd",
        "Thai \u0e44\u0e17\u0e22 Georgian \u10e5\u10d0\u10e0\u10d7",
        "Emoji \ud83d\ude00\ud83c\udf89\ud83d\udc69\u200d\ud83d\ude80 Symbols \u221a\u2192\u00bd",
    };
    private static final String[] FAMILIES = {
        "sans-serif", "sans-serif-light", "sans-serif-condensed", "serif", "monospace", "cursive", "casual",
    };

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(40, 120, 40, 40);
        for (String line : LINES) {
            add(list, line, Typeface.DEFAULT);
        }
        add(list, "Serif \u4e2d\u6587 A\u00e7\u00e3o", Typeface.SERIF);
        for (String family : FAMILIES) {
            add(list, family + " A\u00e7\u00e3o 123", Typeface.create(family, Typeface.NORMAL));
        }
        add(list, "bold A\u00e7\u00e3o", Typeface.create("sans-serif", Typeface.BOLD));
        add(list, "italic A\u00e7\u00e3o", Typeface.create("serif", Typeface.ITALIC));
        add(list, "weight 900", Typeface.create(Typeface.SANS_SERIF, 900, false));
        setContentView(list);
        System.out.println("text drawn families=" + FAMILIES.length + " lines=" + LINES.length);
    }

    private void add(LinearLayout list, String text, Typeface face) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(20);
        view.setTypeface(face);
        list.addView(view);
    }
}
