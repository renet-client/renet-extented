#ifndef RENET_BACKEND_VULKAN_FX_H
#define RENET_BACKEND_VULKAN_FX_H

#include <engine/client/graphics_threaded.h>

#include <array>
#include <cstddef>
#include <cstdint>

inline constexpr uint32_t RENET_VK_CMD_RENDER_FX_QUAD = 0x7F000001u;

inline constexpr uint32_t RENET_VK_FX_SHADER_BASE_GLOW = 0;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_MAGIC_TIP = 1;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_MAGIC_ROPE = 2;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_WIND = 3;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_RAINBOW = 4;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_LIGHTNING = 5;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_TETHER = 6;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_BURST = 7;
inline constexpr uint32_t RENET_VK_FX_SHADER_HOOK_GLOW = 8;
inline constexpr uint32_t RENET_VK_FX_SHADER_SPAWN_FX = 9;
inline constexpr uint32_t RENET_VK_FX_SHADER_HAMMER_HIT = 10;
inline constexpr uint32_t RENET_VK_FX_SHADER_TEE_TAIL = 11;
inline constexpr uint32_t RENET_VK_FX_SHADER_WEAPON_LASER = 12;
inline constexpr uint32_t RENET_VK_FX_SHADER_CURSOR_TRAIL = 13;
inline constexpr uint32_t RENET_VK_FX_SHADER_CURSOR_CLICK = 14;
inline constexpr uint32_t RENET_VK_FX_SHADER_FROST_OVERLAY = 15;
inline constexpr uint32_t RENET_VK_FX_SHADER_ICE_BLOCK = 16;
inline constexpr size_t RENET_VK_FX_SHADER_COUNT = 17;

struct SRenetFxShaderDesc
{
	const char *m_pVertName;
	const char *m_pFragName;
	bool m_Textured;
};

inline constexpr std::array<SRenetFxShaderDesc, RENET_VK_FX_SHADER_COUNT> g_aRenetFxShaders = {{
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_base_glow.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_magic_tip.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_magic_rope.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_wind.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_rainbow.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_lightning.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_tether.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_burst.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hook_glow.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_spawn_fx.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_hammer_hit.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_tee_tail.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_weapon_laser.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_cursor_trail.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_cursor_click.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_frost_overlay.frag.spv", false},
	{"shader/vulkan/prim.vert.spv", "shader/vulkan/fx/fx_ice_block.frag.spv", false},
}};

struct SCommand_RenderFxQuad : public CCommandBuffer::SCommand
{
	SCommand_RenderFxQuad() :
		SCommand(RENET_VK_CMD_RENDER_FX_QUAD) {}

	CCommandBuffer::SState m_State;
	uint32_t m_ShaderId = 0;
	float m_aParams[16]{};
	CCommandBuffer::SVertex m_aVertices[4]{};
};

#endif
