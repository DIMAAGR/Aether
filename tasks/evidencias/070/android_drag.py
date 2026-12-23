"""AET-070: a slow drag on the reference Android, in 12 steps per stroke, photographed before and after lifting.

android_drag.py <adb> <serial> <output directory>
Drives the settings list of Fossify Calendar, already installed, with the mouse command of the emulator.
"""
import subprocess
import sys
import time

adb, serial, S = sys.argv[1], sys.argv[2], sys.argv[3].rstrip("/") + "/"


def r(*a): return subprocess.run([adb, "-s", serial, *map(str, a)], capture_output=True, text=True).stdout



def m(y,b): r('emu','event','mouse',540,y,0,b)
for t in (1,2):
    r('shell','am','force-stop','org.fossify.calendar'); r('shell','am','start','-W','-n','org.fossify.calendar/.activities.SplashActivity.Green'); time.sleep(6)
    r('shell','input','tap',856,216); time.sleep(2.5)
    m(1900,1); time.sleep(.3); at=time.time()
    for a in (1900,1500,1100):
        for n in range(1,13): m(a-400*n//12,1)
        time.sleep(.3)
    print('three strokes',round(time.time()-at-.9,2),'s'); time.sleep(.6)
    r('shell','screencap','-p','/data/local/tmp/c.png'); m(700,0); time.sleep(1.5); r('shell','screencap','-p','/data/local/tmp/d.png')
    for k in 'cd': r('pull',f'/data/local/tmp/{k}.png',f'{S}r{k}{t}.png')
