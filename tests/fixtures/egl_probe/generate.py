#!/usr/bin/env python3
"""Generate both ends of the private GLES 3.0 and 1.1 command stream from the NDK headers.

usage: generate.py GLES3/gl3.h GLES/gl.h OUTPUT_DIR

Every scalar function is encoded from its prototype. A function with pointers
must have a rule below, or be written by hand on both ends (MANUAL). A
prototype without either fails the build, so nothing is silently dropped.
"""
import hashlib
import re
import sys
from pathlib import Path

WIDE = {"GLintptr", "GLsizeiptr", "GLuint64"}
SCALAR = {"GLenum", "GLuint", "GLint", "GLsizei", "GLbitfield", "GLboolean", "GLfloat", "GLfixed", "GLclampx",
          "GLubyte"} | WIDE

# Guest side state or variable payloads. Both ends are hand written.
MANUAL = """glDrawElements glDrawRangeElements glDrawElementsInstanced glDrawArrays glDrawArraysInstanced
glTexImage2D glTexSubImage2D glTexImage3D glTexSubImage3D glCompressedTexImage2D glCompressedTexSubImage2D
glCompressedTexImage3D glCompressedTexSubImage3D glReadPixels glVertexAttribPointer glVertexAttribIPointer
glMapBufferRange glUnmapBuffer glFlushMappedBufferRange glGetBufferPointerv glGetVertexAttribPointerv
glGetString glGetStringi glGetError glFenceSync glIsSync glDeleteSync glClientWaitSync glWaitSync glGetSynciv
glGetProgramBinary glProgramBinary glShaderBinary glFlush glFinish glCheckFramebufferStatus
glVertexPointer glNormalPointer glColorPointer glTexCoordPointer glPointSizePointerOES glGetPointerv glGetFixedv""".split()

# The guest also keeps shadow state, so the public entry point is hand written
# over the generated send_* function.
HOOKED = """glBindBuffer glDeleteBuffers glBindVertexArray glDeleteVertexArrays glPixelStorei glEnableVertexAttribArray
glDisableVertexAttribArray glVertexAttribDivisor glGetIntegerv glEnableClientState glDisableClientState
glClientActiveTexture glBindTexture glActiveTexture glDeleteTextures glFramebufferTexture2D
glCopyTexSubImage2D""".split()

IN = {}   # name -> {param: byte size expression}
OUT = {}  # name -> {param: byte size expression}
for n in "1234":
    for kind in ("f", "i", "ui"):
        IN[f"glUniform{n}{kind}v"] = {"value": f"items(count) * {n} * 4"}
    IN[f"glVertexAttrib{n}fv"] = {"v": f"{n} * 4"}
for n in ("2", "3", "4", "2x3", "3x2", "2x4", "4x2", "3x4", "4x3"):
    a, b = n[0], n[-1]
    IN[f"glUniformMatrix{n}fv"] = {"value": f"items(count) * {a} * {b} * 4"}
for kind in ("iv", "uiv"):
    IN[f"glVertexAttribI4{kind}"] = {"v": "16"}
for kind in ("iv", "uiv", "fv"):
    IN[f"glClearBuffer{kind}"] = {"value": "(buffer == GL_COLOR ? 16 : 4)"}
for name, param in {"Buffers": "buffers", "Framebuffers": "framebuffers", "Renderbuffers": "renderbuffers",
                    "Textures": "textures", "Queries": "ids", "VertexArrays": "arrays", "Samplers": "samplers",
                    "TransformFeedbacks": "ids"}.items():
    n = "count" if name == "Samplers" else "n"
    IN[f"glDelete{name}"] = {param: f"items({n}) * 4"}
    OUT[f"glGen{name}"] = {param: f"items({n}) * 4"}
IN["glDrawBuffers"] = {"bufs": "items(n) * 4"}
IN["glInvalidateFramebuffer"] = IN["glInvalidateSubFramebuffer"] = {"attachments": "items(numAttachments) * 4"}
for kind in ("fv", "iv"):
    IN[f"glTexParameter{kind}"] = {"params": "values(pname) * 4"}
    IN[f"glSamplerParameter{kind}"] = {"param": "4"}
IN["glBufferData"] = {"data": "items(size)"}
IN["glBufferSubData"] = {"data": "items(size)"}
for name, param in {"glBindAttribLocation": "name", "glGetAttribLocation": "name", "glGetUniformLocation": "name",
                    "glGetFragDataLocation": "name", "glGetUniformBlockIndex": "uniformBlockName"}.items():
    IN[name] = {param: f"text({param})"}
for name in ("glGetActiveAttrib", "glGetActiveUniform", "glGetTransformFeedbackVarying"):
    OUT[name] = {"length": "4", "size": "4", "type": "4", "name": "items(bufSize)"}
OUT["glGetProgramInfoLog"] = OUT["glGetShaderInfoLog"] = {"length": "4", "infoLog": "items(bufSize)"}
OUT["glGetShaderSource"] = {"length": "4", "source": "items(bufSize)"}
OUT["glGetActiveUniformBlockName"] = {"length": "4", "uniformBlockName": "items(bufSize)"}
OUT["glGetAttachedShaders"] = {"count": "4", "shaders": "items(maxCount) * 4"}
OUT["glGetShaderPrecisionFormat"] = {"range": "8", "precision": "4"}
IN["glGetActiveUniformsiv"] = {"uniformIndices": "items(uniformCount) * 4"}
OUT["glGetActiveUniformsiv"] = {"params": "items(uniformCount) * 4"}
OUT["glGetUniformIndices"] = {"uniformIndices": "items(uniformCount) * 4"}
STRINGS = {"glShaderSource": ("string", "count", "length"), "glTransformFeedbackVaryings": ("varyings", "count", None),
           "glGetUniformIndices": ("uniformNames", "uniformCount", None)}

# ANGLE bounds these with a buffer size and reports how many values it wrote.
ROBUST = """glGetBooleanv glGetFloatv glGetIntegerv glGetInteger64v glGetBufferParameteriv glGetBufferParameteri64v
glGetFramebufferAttachmentParameteriv glGetProgramiv glGetRenderbufferParameteriv glGetShaderiv glGetTexParameterfv
glGetTexParameteriv glGetUniformfv glGetUniformiv glGetUniformuiv glGetVertexAttribfv glGetVertexAttribiv
glGetVertexAttribIiv glGetVertexAttribIuiv glGetQueryiv glGetQueryObjectuiv glGetIntegeri_v glGetInteger64i_v
glGetActiveUniformBlockiv glGetSamplerParameteriv glGetSamplerParameterfv""".split()
OUT["glGetInternalformativ"] = {"params": "items(bufSize) * 4"}

# OpenGL ES 1.1
for kind in "fx":
    for name in ("LoadMatrix", "MultMatrix"):
        IN[f"gl{name}{kind}"] = {"m": "64"}
    OUT[f"glGetClipPlane{kind}"] = {"equation": "16"}
    for name in ("Light", "Material", "TexEnv"):
        IN[f"gl{name}{kind}v"] = {"params": "values(pname) * 4"}
        OUT[f"glGet{name}{kind}v"] = {"params": "values(pname) * 4"}
    IN[f"glPointParameter{kind}v"] = {"params": "values(pname) * 4"}
IN["glClipPlanef"], IN["glClipPlanex"] = {"eqn": "16"}, {"equation": "16"}
for name in ("glFogfv", "glLightModelfv", "glTexEnviv", "glTexParameterxv"):
    IN[name] = {"params": "values(pname) * 4"}
for name in ("glFogxv", "glLightModelxv", "glMaterialxv"):
    IN[name] = {"param": "values(pname) * 4"}
OUT["glGetTexEnviv"] = OUT["glGetTexParameterxv"] = {"params": "values(pname) * 4"}


def parse(header):
    result = []
    for ret, name, args in re.findall(r"GL_API(?:CALL)?\s+(.*?)\s*GL_APIENTRY\s+(\w+)\s*\((.*?)\);", header, re.S):
        params = []
        if args.strip() != "void":
            for arg in args.split(","):
                match = re.fullmatch(r"\s*(.*?)\s*(\w+)\s*", arg.replace("*const*", "*const* ").replace("**", "** "), re.S)
                # Both ends keep their cursor in p.
                params.append((match[1].strip(), "plane" if match[2] == "p" else match[2]))
        result.append((ret.strip(), name, params))
    return result


def main():
    out = Path(sys.argv[3])
    functions = parse(Path(sys.argv[1]).read_text())
    legacy = parse(Path(sys.argv[2]).read_text())
    if len(functions) != 246 or len(legacy) != 145:
        raise SystemExit(f"unexpected GLES headers: {len(functions)} and {len(legacy)} functions")
    known = {name: (ret, [t for t, _ in params]) for ret, name, params in functions}
    for ret, name, params in legacy:
        if known.get(name, (ret, [t for t, _ in params])) != (ret, [t for t, _ in params]):
            raise SystemExit(f"{name}: the two headers disagree")
    # The rest of ES 1.1 has the name and the contract of ES 3.0.
    legacy = [function for function in legacy if function[1] not in known]
    (out / "legacy.h").write_text("typedef int GLfixed;\ntypedef int GLclampx;\n" + "".join(
        f"{ret} {name}({', '.join(f'{t} {p}' for t, p in params) or 'void'});\n" for ret, name, params in legacy))
    functions += legacy
    names = [name for _, name, _ in functions]
    stale = (set(MANUAL) | set(HOOKED) | set(IN) | set(OUT) | set(STRINGS) | set(ROBUST)) - set(names)
    if stale:
        raise SystemExit(f"rules without a prototype: {sorted(stale)}")
    wire = Path(__file__).with_name("wire.h").read_text()
    digest = int(hashlib.sha256((repr(functions) + Path(__file__).read_text() + wire).encode()).hexdigest()[:8], 16)
    ops = [f"#define WIRE_REVISION 0x{digest:08x}u", "enum {", "    OP_FIRST_GL = 64,"]
    ops += [f"    OP_{name}," for name in names] + ["    OP_LAST_GL", "};"]
    (out / "ops.h").write_text("\n".join(ops) + "\n")

    guest, host, load = [], [], []
    for ret, name, params in functions:
        load.append(f"GL_FUNCTION({name})")
        if name in MANUAL:
            continue
        ins, outs, strings = IN.get(name, {}), OUT.get(name, {}), STRINGS.get(name)
        robust = name in ROBUST
        skip = set(ins) | set(outs) | ({strings[0], strings[2]} if strings else set())
        if robust:
            skip.add(params[-1][1])
        scalars = [(t, p) for t, p in params if p not in skip]
        for kind, param in scalars:
            if kind not in SCALAR:
                raise SystemExit(f"{name}: {kind} {param} has no rule")
        signature = ", ".join(f"{t} {p}" for t, p in params) or "void"
        linkage, symbol = ("static ", f"send_{name}") if name in HOOKED else ("", name)

        fixed = sum(8 if t in WIDE else 4 for t, _ in scalars)
        size = [str(fixed)] + [f"4 + field({p} ? {e} : 0)" for p, e in ins.items()]
        if strings:
            size.append(f"strings_size({strings[1]}, {strings[0]}, {strings[2] or 'NULL'})")
        body = [f"{linkage}{ret} {symbol}({signature}) {{",
                f"    struct context *c = active(); if (!c) return{'' if ret == 'void' else ' 0'};",
                f"    unsigned char *p = put(c, OP_{name}, {' + '.join(size)});",
                f"    if (!p) return{'' if ret == 'void' else ' 0'};"]
        for t, p in scalars:
            body.append(f"    p = {'put64' if t in WIDE else 'putf' if t == 'GLfloat' else 'put32'}(p, {p});")
        for p, e in ins.items():
            body.append(f"    p = put_field(p, {p}, {p} ? {e} : 0);")
        if strings:
            body.append(f"    p = put_strings(p, {strings[1]}, {strings[0]}, {strings[2] or 'NULL'});")
        body.append("    (void)p;")
        synchronous = robust or outs or ret != "void"
        if synchronous:
            if ret != "void":
                body.append("    unsigned int result = 0;")
            body.append(f"    if (!sync_begin(c)) return{'' if ret == 'void' else ' 0'};")
            if ret != "void":
                body.append("    take(&result, 4);")
            if robust:
                body.append(f"    take_values({params[-1][1]});")
            for p, e in outs.items():
                body.append(f"    take({p}, {e});")
            body.append("    sync_end();")
            if ret != "void":
                body.append(f"    return ({ret})result;")
        body.append("}")
        guest.append("\n".join(body))

        case = [f"case OP_{name}: {{"]
        for t, p in scalars:
            reader = "(%s)in64()" % t if t in WIDE else "inf()" if t == "GLfloat" else f"({t})in32()"
            case.append(f"    {t} {p} = {reader};")
        for p, e in ins.items():
            kind = next(t for t, q in params if q == p)
            check = f"text_field({p}_size, {p})" if e.startswith("text(") else f"{p}_size == {e}"
            if name == "glBufferData":
                check = f"(!{p}_size || {check})"
            case += [f"    size_t {p}_size; {kind}{p} = in_field(&{p}_size);", f"    if (!({check})) return refuse();"]
        if strings:
            case += [f"    const GLchar **{strings[0]} = in_strings({strings[1]});",
                     f"    if (!{strings[0]}) return refuse();"]
            if strings[2]:
                case.append(f"    const GLint *{strings[2]} = NULL;")
        case.append("    if (!in_done()) return refuse();")
        arguments = [p for _, p in params]
        if robust:
            element = {"GLboolean": 1, "GLint64": 8}.get(params[-1][0].split()[0], 4)
            values = params[-1][1]
            rest = ", ".join(t for t, _ in params[:-1])
            case += [f"    static void (*robust)({rest}, GLsizei, GLsizei *, {params[-1][0]});",
                     f"    if (!robust && !(robust = gl_symbol(\"{name}RobustANGLE\"))) return refuse();",
                     "    GLsizei written = 0;",
                     f"    {params[-1][0]}{values} = out_reserve(4 + VALUES_LIMIT); {values} = (void *)((char *){values} + 4);",
                     f"    robust({', '.join(arguments[:-1])}, VALUES_LIMIT / {element}, &written, {values});",
                     f"    out_values(written, {element});"]
        else:
            total = " + ".join((["4"] if ret != "void" else []) + [f"field({e})" for e in outs.values()])
            if synchronous:
                case.append(f"    unsigned char *o = out_reserve({total}); if (!o) return refuse();")
                at = "o" if ret == "void" else "o + 4"
                for p, e in outs.items():
                    kind = next(t for t, q in params if q == p)
                    case.append(f"    {kind}{p} = (void *)({at}); ")
                    at += f" + field({e})"
            call = f"gl.{name}({', '.join(arguments)})"
            if ret != "void":
                case += [f"    unsigned int result = (unsigned int){call};", "    memcpy(o, &result, 4);"]
            else:
                case.append(f"    {call};")
            if synchronous:
                case.append(f"    out_length = {total};")
        case.append("    return 1;\n}")
        host.append("\n".join(case))
    (out / "guest.inc").write_text("\n".join(guest) + "\n")
    (out / "host.inc").write_text("\n".join(host) + "\n")
    (out / "functions.inc").write_text("\n".join(load) + "\n")


main()
