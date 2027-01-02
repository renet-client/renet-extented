#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Elliptical tether rings): gParams[0]=(rx, ry, tilt, 0.0),         gParams[1]=(core.rgb, stroke_scale), gParams[2]=(fade_release_0_to_1, 0, 0, 0)
// Mode 1 (Lock-on brackets):        gParams[0]=(dist_px, rot_rad, size_px, 1.0), gParams[1]=(core.rgb, stroke_px)
#ifdef RENET_OPENGL
struct SFxFragPush {
	vec4 gParams[4];
};
uniform SFxFragPush gFx;
#else
layout(push_constant) uniform SFxFragPush {
	layout(offset = 32) vec4 gParams[4];
} gFx;
#endif

#ifdef RENET_OPENGL
out vec4 FragClr;
#else
layout(location = 0) out vec4 FragClr;
#endif

mat2 rot2(float a)
{
	float s = sin(a);
	float c = cos(a);
	return mat2(c, -s, s, c);
}

void main()
{
	float mode = gFx.gParams[0].w;
	vec3 mainCol = vertColor.rgb;
	vec3 coreCol = gFx.gParams[1].rgb;

	if(mode < 0.5)
	{
		float rx = max(gFx.gParams[0].x, 4.0);
		float ry = max(gFx.gParams[0].y, 2.0);
		float tilt = gFx.gParams[0].z;
		float strokePx = max(gFx.gParams[1].w, 0.8);
		float quadHalf = rx * 1.45;

		vec2 p = (texCoord - 0.5) * 2.0 * quadHalf;
		vec2 q = rot2(-tilt) * p;
		float aa = max(length(fwidth(p)), 0.75);

		// Approximate geometric distance to ellipse (rx, ry)
		vec2 norm = vec2(q.x / rx, q.y / ry);
		float len = max(length(norm), 1e-4);
		float dEll = abs(len - 1.0) / length(vec2(q.x / (rx * rx), q.y / (ry * ry)) / len);
		float front = smoothstep(-2.0, 4.0, q.y);
		float depthScale = mix(0.62, 1.0, front);
		float line = smoothstep(strokePx + aa, max(strokePx - aa, 0.0), dEll);
		float halo = exp(-dEll / (strokePx * 2.4 + 1.5)) * 0.55;

		// Secondary counter-tilted thin ring
		vec2 q2 = rot2(tilt) * p;
		float rx2 = rx * 1.15;
		float ry2 = ry * 1.15;
		vec2 n2 = vec2(q2.x / rx2, q2.y / ry2);
		float l2 = max(length(n2), 1e-4);
		float dEll2 = abs(l2 - 1.0) / length(vec2(q2.x / (rx2 * rx2), q2.y / (ry2 * ry2)) / l2);
		float front2 = smoothstep(-2.0, 4.0, q2.y);
		float line2 = smoothstep(strokePx * 0.55 + aa, 0.0, dEll2) * front2 * 0.52;

		float wTotal = (line + halo) * depthScale + line2;
		vec3 rawRgb = mix(mainCol, coreCol, front * 0.85) * (line + halo) * depthScale + mainCol * line2;
		vec3 outRgb = (wTotal > 1e-4) ? clamp(rawRgb / wTotal, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, clamp(wTotal * vertColor.a, 0.0, 1.0));
		return;
	}

	float dist = max(gFx.gParams[0].x, 4.0);
	float rot = gFx.gParams[0].y;
	float quadHalf = max(gFx.gParams[0].z, 12.0);
	float strokePx = max(gFx.gParams[1].w, 1.5);
	float armLen = 11.0;

	vec2 p = rot2(-rot) * ((texCoord - 0.5) * 2.0 * quadHalf);
	vec2 ap = abs(p);
	float aa = max(length(fwidth(p)), 0.75);

	float dx = max(abs(ap.x - dist), max(ap.y - dist, dist - armLen - ap.y));
	float dy = max(abs(ap.y - dist), max(ap.x - dist, dist - armLen - ap.x));
	float dBracket = min(dx, dy);
	float line = smoothstep(strokePx + aa, max(strokePx - aa, 0.0), dBracket);
	float glow = exp(-max(dBracket, 0.0) / 3.8) * 0.6;

	float outA = clamp((line + glow) * vertColor.a, 0.0, 1.0);
	FragClr = vec4(coreCol, outA);
}
