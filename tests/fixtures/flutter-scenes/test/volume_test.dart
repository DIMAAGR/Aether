// How large is what Flutter hands to its renderer? Counts the recorded
// pictures and layers of whole frames, at 1080x2400 pixels. No window, no GPU.
// flutter test --reporter expanded test/volume_test.dart
import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

class Shapes extends CustomPainter {
  Shapes(this.kind, this.count);
  final String kind;
  final int count;
  @override
  void paint(Canvas canvas, Size size) {
    for (var i = 0; i < count; ++i) {
      final x = (i * 37 % 1000) / 1000 * size.width, y = (i * 61 % 1000) / 1000 * size.height;
      final paint = Paint()..color = Color(0xff000000 | i * 7919 % 0xffffff);
      switch (kind) {
        case 'rects':
          canvas.drawRect(Rect.fromLTWH(x, y, 20, 20), paint);
        case 'paths':
          canvas.drawPath(Path()..moveTo(x, y)..cubicTo(x + 30, y, x, y + 30, x + 30, y + 30)..lineTo(x, y + 40)..close(), paint);
      }
    }
  }
  @override
  bool shouldRepaint(Shapes old) => true;
}

void main() {
  final scenes = <String, Widget>{
    'counter': Scaffold(
        appBar: AppBar(title: const Text('Flutter Counter')),
        body: const Center(child: Text('7', style: TextStyle(fontSize: 160))),
        floatingActionButton: FloatingActionButton.large(onPressed: () {}, child: const Icon(Icons.add))),
    'list': Scaffold(
        body: ListView.builder(
            itemCount: 200,
            itemBuilder: (_, i) => ListTile(
                leading: const CircleAvatar(child: Icon(Icons.person)), title: Text('Contact number $i'), subtitle: const Text('Last seen today at noon')))),
    'cards': Scaffold(
        body: GridView.count(crossAxisCount: 4, children: [
      for (var i = 0; i < 100; ++i) Card(elevation: 4, child: Opacity(opacity: 0.8, child: Center(child: Text('$i'))))
    ])),
    for (final n in [100, 1000, 10000]) 'rects$n': CustomPaint(painter: Shapes('rects', n), size: Size.infinite),
    for (final n in [100, 1000, 10000]) 'paths$n': CustomPaint(painter: Shapes('paths', n), size: Size.infinite),
  };
  scenes.forEach((name, scene) {
    testWidgets(name, (tester) async {
      tester.view
        ..physicalSize = const Size(1080, 2400)
        ..devicePixelRatio = 2.75;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(MaterialApp(debugShowCheckedModeBanner: false, home: scene));
      await tester.pumpAndSettle();
      var pictures = 0, bytes = 0, layers = 0;
      void visit(Layer layer) {
        ++layers;
        if (layer is PictureLayer && layer.picture != null) {
          ++pictures;
          bytes += layer.picture!.approximateBytesUsed;
        }
        if (layer is ContainerLayer) {
          for (var child = layer.firstChild; child != null; child = child.nextSibling) {
            visit(child);
          }
        }
      }
      visit(tester.binding.renderViews.first.debugLayer!);
      expect(bytes, greaterThan(0));
      // ignore: avoid_print
      print(jsonEncode({'scene': name, 'layers': layers, 'pictures': pictures, 'bytes': bytes, 'dart': ui.PlatformDispatcher.instance.runtimeType.toString()}));
    });
  });
}
