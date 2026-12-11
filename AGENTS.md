# Contexto de trabalho: Iris-Bot

Leia este arquivo antes de alterar este repositório.

## Objetivo

- Este é o repositório público e independente do Iris-Bot: Engine de sinais, API, widget e, em evolução, o plano do assistente Iris. Deve ser simples de executar e integrar sem conta QuickBit, workspace privado ou acesso ao repositório da API. QuickBit é o primeiro host e a oferta gerenciada; o núcleo OSS não pode depender do control plane privado.
- A API privada vive no repositório irmão `../quickbitlive-api`. A Engine não deve validar JWTs privados nem consultar tabelas de usuários, organizações ou workspaces.
- Migrar para Rust o processamento de sinais e toda a inteligência de produto pertencente à Engine. Serviços externos de IA/RAG/LLM podem permanecer separados temporariamente quando necessário.
- O widget que roda no navegador continua JavaScript/TypeScript e deve poder ser adicionado por qualquer pessoa a um site/projeto próprio usando configuração pública clara.
- O usuário autorizou redesenhar contratos públicos para simplificar a integração. Favorecer contratos pequenos, versionados e documentados; ao remover comportamento antigo, verificar usos no widget, SDKs, frontend e API privada.

## Arquitetura e segurança

- A Engine possui seus próprios IDs opacos, banco/schema, migrações, filas e credenciais.
- A chave do widget é pública e só pode enviar sinais para o projeto autorizado. Chaves de leitura/serviço e token administrativo nunca podem ser expostos no navegador.
- Validar `Origin` e aplicar limites de ingestão por projeto.
- A API privada pode guardar o mapeamento entre seu projeto e `engine_project_id`, mas a Engine não recebe nem interpreta IDs ou tokens de usuário privado.
- O widget deve funcionar diretamente contra a Engine pública, sem depender de endpoints privados.
- Python está permitido temporariamente apenas como serviço separado de IA/RAG/LLM. Não adicionar dependência Python ao caminho principal de API, filas ou domínio Rust; documentar qualquer ponte temporária com autenticação e plano de remoção.

## Estrutura existente

- `src/`: API HTTP Actix e worker da Engine.
- `crates/iris-bot-engine/`: lógica reutilizável de validação, normalização e enrichment.
- `migrations/`: schema próprio da Engine.
- `packages/widget/` e `static/`: widget publicável (`@iris-bot/widget`) e arquivos servidos.
- Consultar `README.md` e `ARCHITECTURE.md` para o estado detalhado, e conferir o código real antes de confiar em afirmações de estado.
- Para a arquitetura alvo dos dois loops (inteligência e assistente), ownership e contratos, consultar `docs/PLATFORM_ARCHITECTURE.md`.
- Para a direção futura do produto Iris e limites de integração com widget/API, consultar também `../quickbitlive-api/docs/IRIS_PLATFORM_VISION.md`; tratá-lo como visão, não como funcionalidade já implementada.

## Regras de trabalho

- Antes de editar, conferir `git status` e preservar alterações locais.
- O usuário autorizou compilação e execução locais. Durante desenvolvimento usar `cargo build --locked` em debug com `CARGO_BUILD_JOBS=1`; reservar `--release` para a validação final. Executar smoke checks locais conforme necessário e consultar workflows GitHub na validação final.
- Atualizar README/ARCHITECTURE quando contratos ou capacidades públicas mudarem.
- Não colocar segredos, dumps ou dados de clientes em código, documentação ou respostas.
- Ao concluir, resumir arquivos alterados, decisões, validações remotas executadas e o próximo passo.

## Estado de migração registrado em 2026-12-06

- 2026-12-08: repositório local renomeado de `quickbitlive-engine` para `iris-bot`; crate `iris-bot-engine`, binário `iris-bot-engine-api`, pacote npm `@iris-bot/widget`, pasta `packages/widget` e env `IRIS_BOT_*` com fallback legado. O remote GitHub mantém o nome antigo até um push significativo.

- API independente de Engine projects: provisão por `/v1/projects`, chave pública de escrita, chave privada de leitura/serviço, validação de origem e ingestão assíncrona de sinais estão implementadas em Rust.
- As rotas administrativas também atualizam nome/origens, substituem a chave pública do widget e a service key de forma idempotente e excluem projetos individualmente ou em lote. A substituição da service key recebe uma chave gerada pelo control plane, revoga somente chaves com exatamente `signals:read` + `intelligence:read`, mantém as chaves do widget intactas e nunca devolve o segredo na resposta.
- Provisioning aceita `create_service_key:false` para integrações que só precisam de escrita pelo widget; manter `true` como default compatível para consumidores standalone.
- O crate Rust cobre validação/enrichment determinístico e partes do processamento Brain; workers de fila também estão em Rust.
- O worker Rust compara sinais novos com membros dos clusters usando reforços determinísticos de categoria/failure mode/tipo/intent e mantém o centróide como fallback (threshold default `0.72`). O embedding SentenceTransformer e o reclustering adaptativo periódico ainda não foram migrados. A Engine tem leituras project-scoped e projeções determinísticas; decisões e processamento mais amplo continuam no pipeline Python legado da API.
- A ponte opcional `EMBEDDING_SERVICE_URL` usa o serviço Python separado com `ENGINE_EMBEDDING_TOKEN`; é só para embeddings, mantém fallback hash no Rust e deve ser removida quando o modelo Rust chegar.
- A ponte `/internal/engine/process` é transitória. Removê-la apenas quando todos os estágios necessários estiverem no caminho Rust/IA separada.
- `.github/workflows/ci.yml` compila separadamente a API e o crate Rust e constrói o widget. O usuário autorizou compilação local em debug com `CARGO_BUILD_JOBS=1`; usar release/GitHub Actions na validação final.
