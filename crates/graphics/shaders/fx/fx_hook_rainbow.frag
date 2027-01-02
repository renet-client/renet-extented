#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Tip lotus):    gParams[0]=(time, charge, fade, rays_enabled), gParams[1]=(angle, hue, open, 0.0),         gParams[2]=(quad_ratio, 0, 0, 0)
// Mode 1 (Rope ribbon):  gParams[0]=(u_hook, u_tee, dist_px, half_w_px), gParams[1]=(time, speed, flow_dir, 1.0),    gParams[2]=(ribbon_width, scale, 0, 0)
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

const float PI = 3.14159265359;
const float TAU = 6.28318530718;

vec3 spectrum(float h)
{
	vec3 c = 0.52 + 0.48 * cos(TAU * (fract(h) + vec3(0.0, 0.333, 0.667)));
	return c;
}

void main()
{
	float mode = gFx.gParams[1].w;

	if(mode < 0.5)
	{
		float time = gFx.gParams[0].x;
		float charge = gFx.gParams[0].y;
		float fade = gFx.gParams[0].z;
		bool raysOn = gFx.gParams[0].w > 0.5;
		float ang = gFx.gParams[1].x;
		float hue = gFx.gParams[1].y;
		float open = clamp(gFx.gParams[1].z, 0.0, 1.0);
		float quadRatio = max(gFx.gParams[2].x, 1.5);

		vec2 p = (texCoord - 0.5) * 2.0 * quadRatio;
		float r = length(p);
		float th = atan(p.y, p.x);
		float aa = max(fwidth(r), 0.014);
		float edgeFade = smoothstep(quadRatio, quadRatio * 0.55, r);

		vec3 rgb = vec3(0.0);
		float energy = 0.0;

		// Soft iridescent nebula corona + core heart
		float aura = exp(-r * 1.15) * (0.45 + 0.25 * sin(th * 3.0 + ang * 0.5));
		rgb += spectrum(hue + th / TAU + r * 0.15) * aura * 0.72;
		energy += aura * 0.48;

		float core = exp(-r * r * 9.5);
		rgb += mix(spectrum(hue + 0.15), vec3(1.0), 0.65) * core * 1.1;
		energy += core * 0.95;

		// 6-petal prismatic lotus ring
		float outerR = mix(0.65, 1.02, charge) * max(open, 0.05);
		float petalSector = mod(th - ang, TAU / 6.0) / (TAU / 6.0);
		float petalTaper = sin(petalSector * PI);
		float petalD = abs(r - outerR);
		float petalW = mix(0.08, 0.15, charge) * petalTaper;
		float petalStroke = smoothstep(petalW + aa, max(petalW - aa, 0.0), petalD) * smoothstep(0.05, 0.15, petalSector) * smoothstep(0.95, 0.85, petalSector);
		vec3 petalCol = spectrum(hue + floor(mod(th - ang, TAU) / (TAU / 6.0)) / 6.0);
		rgb += petalCol * petalStroke * 1.05;
		energy += petalStroke * 0.92;

		// 8 rotating rainbow light rays
		if(raysOn && open > 0.02)
		{
			float rPhase = th + ang * 0.6;
			float rayIdx = floor(mod(rPhase, TAU) / (TAU / 8.0));
			float rayRel = mod(rPhase, TAU / 8.0) - TAU / 16.0;
			float rayDist = abs(rayRel) * r;
			float rayPulse = 0.7 + 0.3 * sin(time * 5.0 + rayIdx * 1.7);
			float rayLen = mix(0.9, 2.2, charge) * rayPulse * open;
			float raySpan = smoothstep(0.25, 0.45, r) * smoothstep(rayLen, 0.3, r);
			float rayW = mix(0.09, 0.02, clamp(r / rayLen, 0.0, 1.0));
			float rayM = smoothstep(rayW + aa, max(rayW - aa, 0.0), rayDist) * raySpan;
			rgb += spectrum(hue + rayIdx / 8.0) * rayM * 0.78;
			energy += rayM * 0.62;
		}

		float outA = clamp(energy * fade * edgeFade * vertColor.a, 0.0, 1.0);
		vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, outA);
		return;
	}

	float uHook = gFx.gParams[0].x;
	float uTee = gFx.gParams[0].y;
	float dist = max(gFx.gParams[0].z, 1.0);
	float halfW = max(gFx.gParams[0].w, 1.0);
	float totalLen = dist / max(uTee - uHook, 1e-4);

	float time = gFx.gParams[1].x;
	float speed = gFx.gParams[1].y;
	float flow = gFx.gParams[1].z;
	float ribbonW = max(gFx.gParams[2].x, 0.4);
	float scale = max(gFx.gParams[2].y, 0.25);

	vec2 p = vec2((texCoord.x - uHook) * totalLen, (texCoord.y - 0.5) * 2.0 * halfW);
	float env = smoothstep(-2.0 * scale, 10.0 * scale, p.x) * smoothstep(dist + 2.0 * scale, dist - 18.0 * scale, p.x);
	float edgeY = smoothstep(halfW, halfW * 0.6, abs(p.y));

	float ph = p.x * (TAU / (90.0 * scale)) - time * 6.0 * speed * flow;
	float centerY = sin(ph) * 3.5 * scale * env;
	float twist = 0.75 + 0.25 * cos(ph);
	float halfRib = 5.4 * scale * ribbonW * twist * max(env, 0.30);
	float dy = (p.y - centerY) / max(halfRib, 0.5);

	vec3 rgb = vec3(0.0);
	float energy = 0.0;

	if(p.x >= -4.0 * scale && p.x <= dist + 4.0 * scale)
	{
		float band = 0.5 + 0.5 * dy;
		float bandHue = band * 0.85 + p.x / (260.0 * scale) - time * 0.6 * speed * flow;
		float stripeProfile = 0.82 + 0.18 * cos(dy * PI * 6.0);
		float coreBand = smoothstep(1.06, 0.82, abs(dy)) * stripeProfile * max(env, 0.25);
		float sheath = exp(-abs(dy) * 1.45) * 0.42 * max(env, 0.25);
		vec3 col = spectrum(bandHue);
		rgb += col * (coreBand * 0.96 + sheath);
		energy += coreBand * 0.94 + sheath * 0.5;
	}

	// Spinning prismatic pinwheel at hook head
	float rHead = length(p);
	if(rHead < 24.0 * scale)
	{
		float th = atan(p.y, p.x) - time * ((flow > 0.0) ? 2.5 : 8.0) * speed;
		float arm = pow(abs(cos(th * 2.0)), 6.0) * smoothstep(16.0 * scale, 1.0 * scale, rHead);
		float hHalo = exp(-rHead / (9.5 * scale)) * 0.68;
		float hCore = exp(-(rHead * rHead) / max((4.5 * scale) * (4.5 * scale), 1.0)) * 0.92;
		vec3 hCol = spectrum(time * 0.4 * speed + th / TAU);
		rgb += hCol * (arm * 0.9 + hHalo) + mix(hCol, vec3(1.0), 0.7) * hCore;
		energy += arm * 0.75 + hHalo * 0.6 + hCore;
	}

	float outA = clamp(energy * edgeY * vertColor.a, 0.0, 1.0);
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
