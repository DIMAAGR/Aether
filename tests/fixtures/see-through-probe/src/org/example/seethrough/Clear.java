package org.example.seethrough;

public final class Clear extends Screen {
    @Override
    int color() {
        return 0xffffcc80;
    }

    @Override
    float part() {
        return 0.5f;
    }
}
