// sun_leaf_alpha.hlsli: an alpha test for the sun's shadow rays that the console code does not have, used
// by the replacements of the twenty RTShadowTrace32HQ / RTShadowTrace32TemporalHQ programs (the sun's
// ray-traced shadows above the title's own setting).
//
// What the console does (every candidate body of those programs; the reading is in the note above
// candidate_decision in e8c962358d862e3f.compute.hlsl): for a non-opaque candidate with the hit record
// r = (instance +52 & 0x3FFF) + the triangle's geometry index of the 116-byte records R,
// - R[r] +4 bit 5 set: the material's texture at a UV made from the candidate's world position decides;
// - else R[r] & 7 == 3: the candidate commits, the whole triangle;
// - else it is rejected.
// No body reads the triangle's own texture coordinates, so a leaf card of the second kind shadows as its
// whole triangles. The local lights' programs do read them (trace_shadow_rays.hlsli, alpha test 1).
//
// What this adds: sun_leaf_alpha() is called where a body takes the second path and has found
// R[r] & 7 == 3, and the candidate commits only if it also passes. It is alpha test 1 of
// shadow_rays_body_at() in trace_shadow_rays.hlsli on the same record, with the same reads:
// - no test, the console's commit stands, where R[r] & 0x3C000 is not 0 or R[r] +84 (the threshold) is
//   not above 0: the cases in which that body runs no alpha test either;
// - the triangle's three vertices from the buffer at R[r] +12 by the candidate's primitive index (the
//   primitive's word: three 7-bit places in its cluster's list of 16-bit vertex numbers), their order
//   by R[r] +4 bit 6;
// - each vertex's UV from the buffer at R[r] +16: its stream word +12 gives the kind (2: two floats;
//   else two signed 16-bit fractions times the scale at +124), the stride and the first byte;
// - the UV at the candidate's barycentrics, times and plus R[r] +68..+83, into the texture at R[r] +52;
//   the candidate passes where its alpha (channel 4) is at least R[r] +84.
// So far the test can only take shadow away from a triangle the console shadows whole.
//
// What this adds for the third path: in the twenty programs the same test also decides a candidate of any
// other kind (R[r] & 7 != 3), which the console's body rejects, where the test is one the local lights'
// body would make (R[r] & 0x3C000 is 0 and R[r] +84 is above 0): such a candidate commits where its alpha
// passes. That adds shadow the console's sun code does not cast: a cut-out that is not of kind 3 shadows
// by its alpha, as it does from a local light. A candidate of another kind for which no test is made
// stays rejected (the local lights' body commits it whole where R[r] +84 is not above 0; that is not
// taken over: a see-through triangle without a test would shadow as a solid one). The first path is
// untouched.
//
// Departures from trace_shadow_rays.hlsli's test, all ours:
// - the texture's level is 0. The local lights' level rises with the ray's t by a factor of their pass
//   (ShadowRaysPass.lod_scale), which the sun's programs do not have;
// - the sampler is the body's own (the one of its first path), and the UV is taken into 0..1 before the
//   sample, as the local lights' sampler would repeat it: the body's sampler words are not read;
// - alpha test 2 (R[r] bit 18: a second texture through a palette of the local lights' pass, table
//   slot 0 +0x1C0) is not made: where the sun's pass has that palette is not read, so such a candidate
//   is decided by test 1 alone.
// Not established: that every record that reaches the test names buffers and a texture as the local
// lights' body expects (it makes the same reads for any record that passes the two conditions above,
// whatever its low bits, but its rays take instances by another mask, 0xD5, than the sun's, 0xE5 near
// and 0xA0 far); what the kinds other than 3 are, and so what now shadows that did not; nothing here was
// run on a card.
//
// Uses the descriptor limits declared by the view heap layout and the caller's
// `view_shifts`, the program's t253 space1. It binds nothing of its own: the heap views are read as
// the bodies already read them (README "Descriptors"), buffers raw, and the sampler is the body's.

#ifndef LARP_SUN_LEAF_ALPHA_INCLUDED
#define LARP_SUN_LEAF_ALPHA_INCLUDED

#include "view_heap_layout.hlsli"

ByteAddressBuffer sun_leaf_raw(uint i) { ByteAddressBuffer r = ResourceDescriptorHeap[i]; return r; }
Texture2D<float4> sun_leaf_tex(uint i) { Texture2D<float4> r = ResourceDescriptorHeap[i]; return r; }

// A byte offset through the raw view at view heap slot `slot`: plus the bytes the view begins before the
// console's (t253), except where the sum passes 2^32 (shifted() of trace_shadow_rays.hlsli).
uint sun_leaf_at(uint slot, uint off)
{
    uint s = view_shifts.Load<uint>(min(slot, 2097151u) * 4);
    uint b = off + s;
    return b < s ? off : b;
}

// The dword that holds byte `off` of the raw view at `slot`, bounded as the translation bounds it. The
// slot is a lane's own (a record names it): indexed per lane.
uint sun_leaf_word(uint slot, uint off)
{
    return sun_leaf_raw(NonUniformResourceIndex(slot)).Load<uint>(sun_leaf_at(slot, (min(off, 2147483584u) >> 2u) * 4));
}

// The same of the records R, whose slot is the pass's, one for every lane.
uint sun_leaf_record(uint records, uint off)
{
    return sun_leaf_raw(records).Load<uint>(sun_leaf_at(records, (min(off, 2147483584u) >> 2u) * 4));
}

// A view heap slot from a record's word: its low 27 bits, kept inside the title's slots.
uint sun_leaf_slot(uint word)
{
    return min(min(((word << 5u) >> 5u), TITLE_LIMIT), NULL_SLOT);
}

// One of the 16-bit vertex numbers of a cluster's list, at byte `at` of the buffer at `slot`.
uint sun_leaf_vertex(uint slot, uint at)
{
    uint w = sun_leaf_word(slot, 2147483644u & at);
    return (1u == (1u & (at >> 1u))) ? (w >> 16u) : (65535u & w);
}

// The UV of the vertex at byte `at` of the UV buffer at `slot`: two floats, or two signed 16-bit fractions
// (not below -1) times `scale`.
float2 sun_leaf_uv(uint slot, uint at, bool floats, float scale)
{
    uint w = sun_leaf_word(slot, at);
    if (floats)
    {
        return asfloat(uint2(w, sun_leaf_word(slot, ((min(at, 2147483584u) >> 2u) + 1u) * 4)));
    }
    precise float x = float(int(uint(int((w & 65535u) << 16u) >> int(16u)))) / 32767.0f;
    precise float y = float(int(uint(int(((w >> 16u) & 65535u) << 16u) >> int(16u)))) / 32767.0f;
    precise float u = scale * max(x, -1.0f);
    precise float v = scale * max(y, -1.0f);
    return float2(u, v);
}

// Whether a candidate of the body's second or third path (R[r] +4 bit 5 clear) commits. `whole`: the
// console's own decision, R[r] & 7 == 3, which stands where no alpha test is made; where one is made the
// candidate commits where its triangle's alpha passes, whatever `whole` is. `records`: the view heap slot
// of R as the body has it; `at`: 116 r, the record's byte offset in R; `primitive` and `bary`: the
// candidate's primitive index and barycentrics; `s`: the body's sampler. The header says what is read and
// what differs from the local lights' test.
bool sun_alpha_commits(bool whole, uint records, uint at, uint primitive, float2 bary, SamplerState s)
{
    uint kinds = sun_leaf_record(records, at);
    float threshold = asfloat(sun_leaf_record(records, at + 84u));
    if ((0u != (245760u & kinds)) || !(0.0f < threshold))
    {
        return whole;
    }
    // The triangle's vertices: the primitive's word p of the buffer at R[r] +12, whose cluster header
    // (two dwords at 12 + (p >> 17 & 0x7FF0)) places the cluster's list of 16-bit vertex numbers.
    uint geometry = sun_leaf_slot(sun_leaf_record(records, at + 12u));
    uint head0 = sun_leaf_word(geometry, 0u);
    uint head1 = sun_leaf_word(geometry, 4u);
    uint words = ((head0 << 4u) & 2097136u) | 12u;
    uint p = sun_leaf_word(geometry, (primitive << 2u) + words);
    uint cluster = 12u + (32752u & (p >> 17u));
    uint cluster0 = sun_leaf_word(geometry, cluster);
    uint cluster1 = sun_leaf_word(geometry, cluster + 4u);
    uint list = (words + (head1 << 2u)) + ((((cluster0 << 2u) & 65536u) | (65535u & cluster1)) << 1u);
    uint corner0 = sun_leaf_vertex(geometry, list + (254u & (p << 1u)));
    uint corner1 = sun_leaf_vertex(geometry, list + (254u & (p >> 6u)));
    uint corner2 = sun_leaf_vertex(geometry, list + (254u & (p >> 13u)));
    bool swapped = 1u == (1u & (sun_leaf_record(records, at + 4u) >> 6u));
    // Their UVs: the stream word of the buffer at R[r] +16.
    uint uvs = sun_leaf_slot(sun_leaf_record(records, at + 16u));
    uint stream = sun_leaf_word(uvs, 12u);
    bool floats = 2u == (15u & stream);
    uint stride = ((60u & (stream >> 3u)) << 8u) >> 8u;
    uint first = 33554428u & (stream >> 7u);
    float scale = floats ? 0.0f : asfloat(sun_leaf_word(uvs, 124u));
    float2 uv0 = sun_leaf_uv(uvs, ((((swapped ? corner2 : corner0) << 8u) >> 8u) * stride) + first, floats, scale);
    float2 uv1 = sun_leaf_uv(uvs, (stride * ((corner1 << 8u) >> 8u)) + first, floats, scale);
    float2 uv2 = sun_leaf_uv(uvs, (stride * (((swapped ? corner0 : corner2) << 8u) >> 8u)) + first, floats, scale);
    // The candidate's UV (the weights 1 - I - J, I, J), through the record's scale and offset.
    precise float w1 = 1.0f - bary.x;
    precise float w0 = w1 - bary.y;
    precise float u01 = (w0 * uv0.x) + (bary.x * uv1.x);
    precise float v01 = (w0 * uv0.y) + (bary.x * uv1.y);
    precise float u = (bary.y * uv2.x) + u01;
    precise float v = (bary.y * uv2.y) + v01;
    float4 fit = asfloat(uint4(sun_leaf_record(records, at + 68u), sun_leaf_record(records, at + 72u), sun_leaf_record(records, at + 76u), sun_leaf_record(records, at + 80u)));
    precise float tu = (fit.x * u) + fit.z;
    precise float tv = (fit.y * v) + fit.w;
    uint image = sun_leaf_slot(sun_leaf_record(records, at + 52u));
    // The local lights' sampler repeats the texture (07c93bfb77fecebb.compute.interface: the address bits
    // of s0's first word are 0). What the body's sampler does outside 0..1 is not read, so the UV is taken
    // into 0..1 here.
    float2 wrapped = float2(tu - floor(tu), tv - floor(tv));
    float alpha = sun_leaf_tex(NonUniformResourceIndex(image)).SampleLevel(s, wrapped, 0.0f).w;
    return alpha >= threshold;
}

// The test for a candidate the console's body commits whole (R[r] & 7 == 3) and for no other: whether it
// passes its triangle's alpha test, or no test is made.
bool sun_leaf_alpha(uint records, uint at, uint primitive, float2 bary, SamplerState s)
{
    return sun_alpha_commits(true, records, at, primitive, bary, s);
}

#endif
