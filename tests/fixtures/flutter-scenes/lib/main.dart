// Animated scenes, and what Flutter itself says each frame cost. Every scene
// runs for four seconds and prints one line of JSON: times in microseconds as
// [p50, p95, p99, most]. "build" is Dart, "raster" is everything from the layer
// tree to the end of eglSwapBuffers, on the raster thread.
//
// A tap changes the colour of a mark in the corner, over any scene and after
// them. Its line names the frame that shows it: when the event happened, when
// Dart got it, and when that frame began and ended on the raster thread, all in
// microseconds of the same clock.
import 'dart:convert';
import 'dart:developer' show Timeline;
import 'dart:math';
import 'dart:ui';

import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';

void main() => runApp(const MaterialApp(debugShowCheckedModeBanner: false, home: Scenes()));

class Shapes extends CustomPainter {
  Shapes(this.kind, this.count, this.turn);
  final String kind;
  final int count;
  final double turn;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawColor(const Color(0xff102030), BlendMode.src);
    for (var i = 0; i < count; ++i) {
      final x = ((i * 37 % 1000) / 1000 + turn) % 1 * size.width, y = (i * 61 % 1000) / 1000 * size.height;
      final paint = Paint()..color = Color(0xff000000 | i * 7919 % 0xffffff);
      if (kind == 'rects') {
        canvas.drawRect(Rect.fromLTWH(x, y, 20, 20), paint);
      } else {
        canvas.drawPath(Path()..moveTo(x, y)..cubicTo(x + 30, y, x, y + 30, x + 30, y + 30)..lineTo(x, y + 40)..close(), paint);
      }
    }
  }
  @override
  bool shouldRepaint(Shapes old) => true;
}

class Scenes extends StatefulWidget {
  const Scenes({super.key});
  @override
  State<Scenes> createState() => _ScenesState();
}

class _ScenesState extends State<Scenes> with SingleTickerProviderStateMixin {
  static const names = ['one', 'text', 'list', 'cards', 'blur', 'rects100', 'rects1000', 'rects10000', 'paths100', 'paths1000'];
  static const length = Duration(seconds: 4);
  final scroll = ScrollController();
  final timings = <FrameTiming>[];
  late final Ticker ticker;
  Duration began = Duration.zero;
  double turn = 0;
  int at = 0;
  bool marked = false;
  final taps = <({int event, int heard, int frame, String scene})>[];

  @override
  void initState() {
    super.initState();
    SchedulerBinding.instance.addTimingsCallback(timed);
    ticker = createTicker((now) {
      if (now - began >= length) {
        report();
        began = now;
        ++at;
      }
      if (at == names.length) {
        ticker.stop();
        // ignore: avoid_print
        print('scenes done');
      }
      turn = (now - began).inMicroseconds / length.inMicroseconds;
      if (scroll.hasClients) scroll.jumpTo(turn * 4000);
      setState(() {});
    })..start();
  }

  void timed(List<FrameTiming> rows) {
    timings.addAll(rows);
    for (final row in rows) {
      for (final tap in taps.where((tap) => tap.frame == row.frameNumber)) {
        // ignore: avoid_print
        print('tap ${jsonEncode({
          'scene': tap.scene, 'event': tap.event, 'heard': tap.heard, 'build': row.timestampInMicroseconds(FramePhase.buildStart),
          'raster': row.timestampInMicroseconds(FramePhase.rasterStart), 'done': row.timestampInMicroseconds(FramePhase.rasterFinish),
        })}');
      }
      taps.removeWhere((tap) => tap.frame <= row.frameNumber);
    }
  }

  void tapped(PointerDownEvent event) {
    final heard = Timeline.now, scene = at < names.length ? names[at] : 'still';
    setState(() => marked = !marked);
    SchedulerBinding.instance.addPostFrameCallback((_) {
      taps.add((event: event.timeStamp.inMicroseconds, heard: heard, frame: PlatformDispatcher.instance.frameData.frameNumber, scene: scene));
    });
  }

  void report() {
    // The first frames of a scene prepare programs and glyphs: told apart.
    final all = [...timings];
    timings.clear();
    List<int> of(Iterable<FrameTiming> rows, Duration Function(FrameTiming) what) {
      final sorted = [for (final row in rows) what(row).inMicroseconds]..sort();
      if (sorted.isEmpty) return [];
      return [for (final p in [.5, .95, .99, 1.0]) sorted[min(sorted.length - 1, (p * sorted.length).floor())]];
    }
    final steady = all.skip(10);
    // ignore: avoid_print
    print('scene ${jsonEncode({
      'scene': names[at], 'frames': all.length, 'build': of(steady, (t) => t.buildDuration), 'raster': of(steady, (t) => t.rasterDuration),
      'wait': of(steady, (t) => t.vsyncOverhead), 'span': of(steady, (t) => t.totalSpan), 'first_raster': of(all.take(10), (t) => t.rasterDuration),
    })}');
  }

  @override
  Widget build(BuildContext context) => Listener(
    onPointerDown: tapped,
    behavior: HitTestBehavior.opaque,
    child: Stack(textDirection: TextDirection.ltr, children: [
      Positioned.fill(child: scene()),
      Positioned(left: 0, top: 40, width: 40, height: 40, child: ColoredBox(color: marked ? Colors.green : Colors.orange)),
    ]),
  );

  Widget scene() {
    if (at == names.length) return const Scaffold(body: Center(child: Text('done')));
    final name = names[at];
    final digits = name.indexOf(RegExp(r'\d'));
    if (digits > 0) return CustomPaint(painter: Shapes(name.substring(0, digits), int.parse(name.substring(digits)), turn), size: Size.infinite);
    return Scaffold(
      body: switch (name) {
        'one' => Align(alignment: Alignment(turn * 2 - 1, 0), child: const SizedBox.square(dimension: 60, child: ColoredBox(color: Colors.red))),
        'text' => Center(child: Text((turn * 100000).toInt().toString().padLeft(6, '0'), style: const TextStyle(fontSize: 70))),
        'list' => ListView.builder(controller: scroll, itemCount: 400, itemBuilder: (_, i) => ListTile(
            leading: const CircleAvatar(child: Icon(Icons.person)), title: Text('Contact number $i'), subtitle: const Text('Last seen today at noon'))),
        'cards' => GridView.count(controller: scroll, crossAxisCount: 4, children: [
            for (var i = 0; i < 400; ++i) Card(elevation: 4, child: Opacity(opacity: .8, child: Center(child: Text('$i'))))]),
        _ => Stack(children: [
            const Center(child: Text('BLUR', style: TextStyle(fontSize: 90))),
            BackdropFilter(filter: ImageFilter.blur(sigmaX: 1 + turn * 10, sigmaY: 1 + turn * 10), child: const SizedBox.expand())]),
      },
    );
  }
}
