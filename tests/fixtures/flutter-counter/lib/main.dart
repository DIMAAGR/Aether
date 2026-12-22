import 'package:flutter/material.dart';

void main() => runApp(const MaterialApp(debugShowCheckedModeBanner: false, home: Counter()));

/// The number is large and the background follows it, so one tap changes most of the frame.
class Counter extends StatefulWidget {
  const Counter({super.key});
  @override
  State<Counter> createState() => _CounterState();
}

class _CounterState extends State<Counter> {
  var _count = 0;

  @override
  Widget build(BuildContext context) => Scaffold(
        backgroundColor: _count.isEven ? Colors.white : Colors.amber,
        appBar: AppBar(title: const Text('Flutter Counter')),
        body: Center(child: Text('$_count', style: const TextStyle(fontSize: 160, color: Colors.black))),
        floatingActionButton: FloatingActionButton.large(
          onPressed: () {
            setState(() => _count++);
            // print reaches logcat in release. The campaign reads it.
            // ignore: avoid_print
            print('counter=$_count');
          },
          child: const Icon(Icons.add),
        ),
      );
}
