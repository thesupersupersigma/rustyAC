# SPDX-License-Identifier: GPL-3.0-or-later
# Task Q3: the heads of the basic blocks of CSP functions, as csp_oracle's `=` breaks (generic.rs).
#   python blocks.py <dwrite.dll> <rva>...           CSP_ORACLE_BREAK's list: rva=,rva=,...
#   python blocks.py <dwrite.dll> --dis <rva>...     the code in address order, constants resolved
#   python blocks.py <dwrite.dll> --count <rva>...   instructions and blocks of each
# Follows the code from the entry: both ways at a branch, jumps out of the function left alone.
import struct, sys
import capstone
from capstone import x86

data = open(sys.argv[1], "rb").read()
pe = struct.unpack_from("<I", data, 0x3C)[0]
table = pe + 24 + struct.unpack_from("<H", data, pe + 20)[0]
sections = [struct.unpack_from("<8sIIII", data, table + 40 * i) for i in range(struct.unpack_from("<H", data, pe + 6)[0])]
starts = None


def off(rva):
    return next(raw + rva - va for _, vs, va, rs, raw in sections if va <= rva < va + max(vs, rs))


def pdata():
    """.pdata's function starts (a chained chunk's own start is not one)."""
    va, size = struct.unpack_from("<II", data, pe + 24 + 112 + 24)
    out = set()
    for i in range(0, size, 12):
        b, _, u = struct.unpack_from("<III", data, off(va) + i)
        if b and not (data[off(u & ~1)] >> 3) & 4:
            out.add(b)
    return out


md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
md.detail = True


def blocks(f):
    """{head: [instructions]} of the function at f."""
    global starts
    starts = starts or pdata()
    leaders, todo, ins, flow = {f}, [f], {}, set()
    while todo:
        a = todo.pop()
        while a not in ins:
            i = next(md.disasm(data[off(a):off(a) + 16], a))
            ins[a] = i
            if i.group(x86.X86_GRP_RET) or i.mnemonic == "int3":
                break
            if i.group(x86.X86_GRP_JUMP):
                op = i.operands[0]
                if op.type != x86.X86_OP_IMM:
                    print(f"indirect jump at +{a:#x}: {i.op_str}", file=sys.stderr)
                elif op.imm == f or op.imm not in starts:
                    leaders.add(op.imm)
                    todo.append(op.imm)
                if i.mnemonic == "jmp":
                    break
                leaders.add(a + i.size)
            a += i.size
    out, head, last = {}, None, None
    for a in sorted(ins):
        if a in leaders or last != a:
            head = a
            out[head] = []
        out[head].append(ins[a])
        last = a + ins[a].size
    return out


def constant(i):
    """What a rip-relative operand names: its address, and its value in a section of constants."""
    for op in i.operands:
        if op.type == x86.X86_OP_MEM and op.mem.base == x86.X86_REG_RIP:
            at = i.address + i.size + op.mem.disp
            sec = next((s for s in sections if s[2] <= at < s[2] + s[1]), None)
            if sec and sec[0].startswith(b".rdata"):
                b = data[off(at):off(at) + 8]
                return f"  ; +{at:#x} f32 {struct.unpack('<f', b[:4])[0]!r} f64 {struct.unpack('<d', b)[0]!r} u32 {struct.unpack('<I', b[:4])[0]:#x}"
            return f"  ; +{at:#x}"
    return ""


args = sys.argv[2:]
mode = args.pop(0) if args[0].startswith("--") else ""
heads = []
for f in (int(a, 16) for a in args):
    b = blocks(f)
    if mode == "--count":
        print(f"+{f:#x} {sum(len(i) for i in b.values())} instructions, {len(b)} blocks")
    elif mode == "--dis":
        for head, code in b.items():
            print(f"+{head:#x}:")
            for i in code:
                print(f"  {i.address:x} {i.mnemonic} {i.op_str}{constant(i)}")
    else:
        heads += [f"{h:x}=" for h in b if h != f]
if not mode:
    print(",".join(heads))
