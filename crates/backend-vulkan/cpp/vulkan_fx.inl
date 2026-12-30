// Included inside CCommandProcessorFragment_Vulkan.

[[nodiscard]] bool CreateFxGraphicsPipelines()
{
	bool Ret = true;
	for(size_t s = 0; s < RENET_VK_FX_SHADER_COUNT; ++s)
	{
		const auto &Desc = g_aRenetFxShaders[s];
		const EVulkanBackendTextureModes TexMode = Desc.m_Textured ? VULKAN_BACKEND_TEXTURE_MODE_TEXTURED : VULKAN_BACKEND_TEXTURE_MODE_NOT_TEXTURED;
		for(size_t i = 0; i < VULKAN_BACKEND_BLEND_MODE_COUNT; ++i)
		{
			for(size_t j = 0; j < VULKAN_BACKEND_CLIP_MODE_COUNT; ++j)
			{
				Ret &= CreateStandardGraphicsPipelineImpl(Desc.m_pVertName, Desc.m_pFragName, m_aFxPipelines[s], TexMode, EVulkanBackendBlendModes(i), EVulkanBackendClipModes(j), false, true);
			}
		}
	}
	return Ret;
}

void DestroyFxGraphicsPipelines()
{
	for(auto &Container : m_aFxPipelines)
		Container.Destroy(m_VKDevice);
}

void Cmd_RenderFxQuad_FillExecuteBuffer(SRenderCommandExecuteBuffer &ExecBuffer, const SCommand_RenderFxQuad *pCommand)
{
	const bool ShaderValid = pCommand->m_ShaderId < RENET_VK_FX_SHADER_COUNT;
	if(ShaderValid && g_aRenetFxShaders[pCommand->m_ShaderId].m_Textured && GetIsTextured(pCommand->m_State))
	{
		const size_t AddressModeIndex = GetAddressModeIndex(pCommand->m_State);
		ExecBuffer.m_aDescriptors[0] = m_vTextures[pCommand->m_State.m_Texture].m_aVKStandardTexturedDescrSets[AddressModeIndex];
	}

	ExecBuffer.m_IndexBuffer = m_IndexBuffer;
	ExecBuffer.m_EstimatedRenderCallCount = 1;
	ExecBufferFillDynamicStates(pCommand->m_State, ExecBuffer);
}

[[nodiscard]] bool Cmd_RenderFxQuad(const SCommand_RenderFxQuad *pCommand, SRenderCommandExecuteBuffer &ExecBuffer)
{
	if(pCommand->m_ShaderId >= RENET_VK_FX_SHADER_COUNT)
		return true;

	std::array<float, (size_t)4 * 2> m;
	GetStateMatrix(pCommand->m_State, m);

	const bool ShaderTextured = g_aRenetFxShaders[pCommand->m_ShaderId].m_Textured;
	bool IgnoredTextured = false;
	size_t BlendModeIndex = 0;
	size_t DynamicIndex = 0;
	size_t AddressModeIndex = 0;
	GetStateIndices(ExecBuffer, pCommand->m_State, IgnoredTextured, BlendModeIndex, DynamicIndex, AddressModeIndex);

	const bool BindTexture = ShaderTextured && GetIsTextured(pCommand->m_State);
	auto &Container = m_aFxPipelines[pCommand->m_ShaderId];
	auto &PipeLayout = GetPipeLayout(Container, ShaderTextured, BlendModeIndex, DynamicIndex);
	auto &PipeLine = GetPipeline(Container, ShaderTextured, BlendModeIndex, DynamicIndex);

	VkCommandBuffer *pCommandBuffer;
	if(!GetGraphicCommandBuffer(pCommandBuffer, ExecBuffer.m_ThreadIndex))
		return false;
	auto &CommandBuffer = *pCommandBuffer;

	BindPipeline(ExecBuffer.m_ThreadIndex, CommandBuffer, ExecBuffer, PipeLine, pCommand->m_State);

	VkBuffer VKBuffer;
	SDeviceMemoryBlock VKBufferMem;
	size_t BufferOff = 0;
	if(!CreateStreamVertexBuffer(ExecBuffer.m_ThreadIndex, VKBuffer, VKBufferMem, BufferOff, pCommand->m_aVertices, sizeof(CCommandBuffer::SVertex) * 4))
		return false;

	std::array<VkBuffer, 1> aVertexBuffers = {VKBuffer};
	std::array<VkDeviceSize, 1> aOffsets = {(VkDeviceSize)BufferOff};
	vkCmdBindVertexBuffers(CommandBuffer, 0, 1, aVertexBuffers.data(), aOffsets.data());
	vkCmdBindIndexBuffer(CommandBuffer, ExecBuffer.m_IndexBuffer, 0, VK_INDEX_TYPE_UINT32);

	if(BindTexture)
	{
		vkCmdBindDescriptorSets(CommandBuffer, VK_PIPELINE_BIND_POINT_GRAPHICS, PipeLayout, 0, 1, &ExecBuffer.m_aDescriptors[0].m_Descriptor, 0, nullptr);
	}

	vkCmdPushConstants(CommandBuffer, PipeLayout, VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof(SUniformGPos), m.data());
	vkCmdPushConstants(CommandBuffer, PipeLayout, VK_SHADER_STAGE_FRAGMENT_BIT, sizeof(SUniformGPos), sizeof(pCommand->m_aParams), pCommand->m_aParams);
	vkCmdDrawIndexed(CommandBuffer, 6, 1, 0, 0, 0);
	return true;
}
