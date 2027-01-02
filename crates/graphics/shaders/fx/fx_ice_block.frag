#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// gParams[0]: (time_s, cracks_enabled 0/1, crack_progress 0..1, seed)
// gParams[1]: (appear 0..1, 0, 0, 0)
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

float hash21(vec2 p)
{
	p = fract(p * vec2(234.34, 435.345));
	p += dot(p, p + 34.23);
	return fract(p.x * p.y);
}

float sdRoundedBox(vec2 p, vec2 b, float r)
{
	vec2 q = abs(p) - b + r;
	return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float sdSegment(vec2 p, vec2 a, vec2 b)
{
	vec2 pa = p - a;
	vec2 ba = b - a;
	float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
	return length(pa - ba * h);
}

float voronoiEdge(vec2 x)
{
	vec2 n = floor(x);
	vec2 f = fract(x);
	vec2 mg = vec2(0.0);
	vec2 mr = vec2(0.0);
	float md = 8.0;
	for(int j = -1; j <= 1; ++j)
	{
		for(int i = -1; i <= 1; ++i)
		{
			vec2 g = vec2(float(i), float(j));
			vec2 o = vec2(hash21(n + g), hash21(n + g + 17.3));
			vec2 r = g + o - f;
			float d = dot(r, r);
			if(d < md)
			{
				md = d;
				mr = r;
				mg = g;
			}
		}
	}
	float edge = 8.0;
	for(int j = -1; j <= 1; ++j)
	{
		for(int i = -1; i <= 1; ++i)
		{
			vec2 g = mg + vec2(float(i), float(j));
			vec2 o = vec2(hash21(n + g), hash21(n + g + 17.3));
			vec2 r = g + o - f;
			if(dot(mr - r, mr - r) > 1e-5)
				edge = min(edge, dot(0.5 * (mr + r), normalize(r - mr)));
		}
	}
	return edge;
}

void main()
{
	float time = gFx.gParams[0].x;
	bool cracksOn = gFx.gParams[0].y > 0.5;
	float crackProg = clamp(gFx.gParams[0].z, 0.0, 1.0);
	float seed = gFx.gParams[0].w;
	float appear = clamp(gFx.gParams[1].x, 0.0, 1.0);

	// Local block coords [-1, 1] inside quad (box sits at [-0.82, 0.82])
	vec2 p = (texCoord - 0.5) * 2.0;
	float r = length(p);
	float aa = max(length(fwidth(p)), 0.015);
	float dBox = sdRoundedBox(p, vec2(0.82, 0.84), 0.14);

	// Outward radial freeze mask when ice cube appear animation is active
	float freezeMask = 1.0;
	float freezeFrontier = 0.0;
	if(appear < 0.999)
	{
		float easeA = 1.0 - pow(1.0 - appear, 2.3);
		float frontR = mix(0.04, 1.28, easeA);
		float angP = atan(p.y, p.x);
		float crystalEdge = 0.065 * sin(angP * 6.0 + seed * 3.1) + 0.035 * cos(angP * 11.0 - seed * 2.3);
		freezeMask = smoothstep(frontR + 0.12, frontR - 0.08, r + crystalEdge);
		freezeFrontier = exp(-abs(r + crystalEdge - frontR) * 14.0) * (1.0 - appear * 0.75) * smoothstep(0.0, 0.15, appear);
		if(freezeMask <= 0.002 && freezeFrontier <= 0.002)
		{
			FragClr = vec4(0.0);
			return;
		}
	}

	float inside = smoothstep(aa, -aa, dBox);
	if(inside <= 0.002)
	{
		// Soft icy outer frost rim halo
		float outerGlow = exp(-max(dBox, 0.0) * 10.5) * 0.35 * freezeMask;
		FragClr = vec4(vertColor.rgb, outerGlow * vertColor.a);
		return;
	}

	vec3 baseIce = vertColor.rgb;
	vec3 deepIce = baseIce * vec3(0.45, 0.72, 0.96);
	vec3 brightIce = mix(baseIce, vec3(0.95, 0.99, 1.0), 0.78);

	// 2.5D beveled top/left highlight & bottom/right deep shadow facets
	float bevel = smoothstep(0.0, -0.24, dBox);
	float topLeftRim = clamp((-p.x - p.y) * 0.45 + 0.35, 0.0, 1.0) * (1.0 - bevel);
	float botRightShade = clamp((p.x + p.y) * 0.45 + 0.25, 0.0, 1.0) * (1.0 - bevel);

	// Diagonal internal crystalline facets + crisp diagonal specular streaks
	float facet1 = smoothstep(-0.08, 0.08, p.x * 0.75 + p.y * 0.65 - 0.18);
	float facet2 = smoothstep(-0.06, 0.06, p.x * 0.45 - p.y * 0.85 + 0.25);
	float streak1 = exp(-pow((p.x + p.y + 0.28) * 5.2, 2.0)) * 0.55;
	float streak2 = exp(-pow((p.x + p.y - 0.22) * 8.5, 2.0)) * 0.38;
	float shimmer = 0.85 + 0.15 * sin(time * 2.4 + (p.x - p.y) * 3.0 + seed);

	// Transparent middle pocket so ninja / player tee skin inside remains clearly readable
	float centerWindow = smoothstep(0.80, 0.18, length(p * vec2(1.0, 0.95)));
	float bodyAlpha = mix(0.84, 0.32, centerWindow) * (0.88 + 0.12 * facet1);

	// Outer crisp frost border rim
	float rimLine = smoothstep(0.065 + aa, 0.0, abs(dBox + 0.028));
	float innerChamfer = smoothstep(0.03 + aa, 0.0, abs(dBox + 0.15)) * 0.45;

	// Ice cracks radiating from corners/edges
	float crackMask = 0.0;
	if(cracksOn)
	{
		float vor = voronoiEdge(p * 3.6 + vec2(seed * 0.37, -seed * 0.21));
		float netCrack = 1.0 - smoothstep(0.008, 0.045, vor);
		float s1 = sdSegment(p, vec2(-0.78, -0.72), vec2(-0.22, -0.34));
		float s2 = sdSegment(p, vec2(-0.22, -0.34), vec2(-0.08, -0.58));
		float s3 = sdSegment(p, vec2(0.76, 0.68), vec2(0.28, 0.26));
		float s4 = sdSegment(p, vec2(0.28, 0.26), vec2(0.45, -0.10));
		float mainCracks = smoothstep(0.025 + aa, 0.004, min(min(s1, s2), min(s3, s4)));
		float crackReach = mix(0.32, 1.0, crackProg);
		float edgeBias = smoothstep(0.15, 0.85, length(p));
		crackMask = clamp(mainCracks * 0.75 + netCrack * edgeBias * 0.85, 0.0, 1.0) * crackReach;
	}

	vec3 col = mix(deepIce, baseIce, 0.45 + 0.35 * facet1 + 0.20 * facet2);
	col = mix(col, deepIce * 0.78, botRightShade * 0.55);
	col = mix(col, brightIce, clamp(topLeftRim * 0.72 + (streak1 + streak2) * shimmer + rimLine * 0.85 + innerChamfer * 0.5 + crackMask * 0.92 + freezeFrontier * 0.90, 0.0, 1.0));

	float finalAlpha = clamp(((bodyAlpha + rimLine * 0.35 + (streak1 + streak2) * 0.22 + crackMask * 0.45) * freezeMask + freezeFrontier * 0.55) * inside * vertColor.a, 0.0, 0.96);
	FragClr = vec4(col, finalAlpha);
}
