"""Exercise the packaged VAD and ASR with synthetic audio only."""
import array
import ctypes as c
import math
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import wave

app = Path(sys.argv[1]) / "Contents"
models = app / "Resources/sensevoice"
lib = c.CDLL(sys.argv[2] if len(sys.argv)>2 else str(app / "Frameworks/SpeechGate.dylib"))
lib.od_gate_open.restype = c.c_void_p
lib.od_gate_open.argtypes = [c.c_char_p]
lib.od_gate_close.argtypes = [c.c_void_p]
lib.od_gate_feed.argtypes = [c.c_void_p,c.POINTER(c.c_float),c.c_int,c.POINTER(c.c_int16),
                             c.POINTER(c.c_int),c.POINTER(c.c_int)]
with tempfile.TemporaryDirectory() as temp:
    source = Path(temp)/"command.aiff"
    clip = source.with_suffix(".wav")
    subprocess.run(["say","-v","Tingting","-r","165","-o",source,
                    "打开 QQ 音乐，播放光辉岁月。"],check=True)
    subprocess.run(["afconvert","-f","WAVE","-d","LEI16@16000","-c","1",source,clip],check=True)
    with wave.open(str(clip)) as f:
        assert (f.getframerate(),f.getnchannels(),f.getsampwidth()) == (16000,1,2)
        voice = [i/32768 for i in array.array("h", f.readframes(f.getnframes()))]

def run(name, signal, noise, expected=True):
    random.seed(33)
    samples = [0.0]*48000 + signal + [0.0]*40000
    gate = lib.od_gate_open(bytes(models/"silero_vad.onnx"))
    assert gate
    start,end = c.c_int(),c.c_int()
    raw = bytearray()
    try:
        for pos in range(0,len(samples),1024):
            block = [x+noise*(random.uniform(-1,1)+math.sin(.019635*(pos+i)))
                     for i,x in enumerate(samples[pos:pos+1024])]
            n=len(block)
            out=(c.c_int16*n)()
            state=lib.od_gate_feed(gate,(c.c_float*n)(*block),n,out,c.byref(start),c.byref(end))
            raw.extend(bytes(out))
            if state==2:
                break
    finally:
        lib.od_gate_close(gate)
    print(name, state, start.value/16000, end.value/16000, flush=True)
    if not expected:
        assert state==0
        return
    assert state==2 and start.value<55000 and end.value>48000+len(signal)-10000
    text=subprocess.check_output([app / "MacOS" / (app.parent.stem + "ASR"),models/"model.int8.onnx",models/"tokens.txt"],
                                 input=raw[start.value*2:end.value*2]).decode().strip()
    print(text, flush=True)
    assert text.lower().replace(" ","").replace("，","").rstrip("。")=="打开qq音乐播放光辉岁月"

run("silence",[],0,False)
run("fan",[],.006,False)
run("click",[.8]*80,0,False)
run("normal",voice,0)
run("quiet",[v*.025 for v in voice],.00008)
run("noise",voice,.006)
# The comma in the Tingting sample spans 2.45–2.74 s.
run("pause",voice[:41600]+[0.0]*9600+voice[41600:],.0001)
