[Skip to main content](https://www.quicknode.com/docs/hyperliquid/api-overview#__docusaurus_skipToContent_fallback)

[![Quicknode Logo](https://www.quicknode.com/docs/img/qnLogotype.svg)](https://www.quicknode.com/)

[GUIDES](https://www.quicknode.com/guides) [// API DOCUMENTATION](https://www.quicknode.com/docs/welcome) [COURSES](https://www.quicknode.com/courses) [SAMPLE APPS](https://www.quicknode.com/sample-app-library) [CHANGELOG](https://www.quicknode.com/docs/changelog) [VIDEO TUTORIALS](https://www.youtube.com/@Quicknode)

Search`` `K`

[Sign in](https://www.quicknode.com/login) [Try free](https://www.quicknode.com/signup?utm_source=internal&utm_campaign=docs&utm_content=hyperliquid)

- [All Documentation](https://www.quicknode.com/docs/welcome)
- Hyperliquid

- // GETTING STARTED

- [Hyperliquid Overview](https://www.quicknode.com/docs/hyperliquid)
- // MAKING API REQUESTS

- [QuickStart](https://www.quicknode.com/docs/hyperliquid/quickstart)
- [Endpoints](https://www.quicknode.com/docs/hyperliquid/endpoints)
- [Pricing](https://www.quicknode.com/docs/hyperliquid/pricing)
- [Security](https://www.quicknode.com/docs/hyperliquid/endpoint-security)
- [Error Codes](https://www.quicknode.com/docs/hyperliquid/error-references)
- // API REFERENCE

- [API Overview](https://www.quicknode.com/docs/hyperliquid/api-overview)

[Hyperliquid HyperCore](https://www.quicknode.com/docs/hyperliquid/api-overview#)

[Hyperliquid HyperEVM](https://www.quicknode.com/docs/hyperliquid/api-overview#)

- // MARKETPLACE

- [Supported Add-Ons](https://www.quicknode.com/docs/hyperliquid/marketplace-addons)
- // PRODUCTS

- [Streams](https://www.quicknode.com/docs/streams/getting-started)
- [Webhooks](https://www.quicknode.com/docs/webhooks/getting-started)
- // DEVELOPER RESOURCES

- [Faucet](https://faucet.quicknode.com/hyperliquid)
- [Guides](https://www.quicknode.com/guides/tags/hyperliquid)
- [Sample Apps](https://www.quicknode.com/sample-app-library)
- [Courses](https://www.quicknode.com/courses)

# Hyperliquid API Overview

Copy page

Updated on

Feb 27, 2026

On this page

Complete Hyperliquid Data Stack - YouTube

[Photo image of Quicknode](https://www.youtube.com/channel/UC3lhedwc0EISreYiYtQ-Gjg?embeds_referring_euri=https%3A%2F%2Fwww.quicknode.com%2F)

Quicknode

141K subscribers

[Complete Hyperliquid Data Stack](https://www.youtube.com/watch?v=hmLp8unjClU)

Quicknode

Search

Watch later

Share

Copy link

Info

Shopping

Tap to unmute

If playback doesn't begin shortly, try restarting your device.

More videos

## More videos

You're signed out

Videos you watch may be added to the TV's watch history and influence TV recommendations. To avoid this, cancel and sign in to YouTube on your computer.

CancelConfirm

Share

Include playlist

An error occurred while retrieving sharing information. Please try again later.

[Why am I seeing this?](https://support.google.com/youtube/answer/9004474?hl=en)

[Watch on](https://www.youtube.com/watch?v=hmLp8unjClU&embeds_referring_euri=https%3A%2F%2Fwww.quicknode.com%2F)

0:00

0:00 / 6:14

•Live

•

Quicknode provides comprehensive API access to Hyperliquid's dual-layer architecture, supporting both **HyperCore** trading infrastructure and **HyperEVM** smart contract capabilities. Using your Hyperliquid endpoint, you can seamlessly access:

**HyperCore APIs:**

- **Info Endpoints** (`/info` path) - Query comprehensive market data, user positions, order status, trading history, vault analytics, and exchange state through 50+ specialized methods covering perpetual and spot markets
- **Data Streams** \- Real-time streaming of trades, orders, events, and blockchain data via high-performance gRPC and JSON-RPC/WebSocket APIs
- **REST API** \- Trading operations (build, sign, and send orders), builder fee approval management, market discovery (list markets, open orders, order status), and order validation via HTTP REST endpoints
- **JSON-RPC API** (`/hypercore` path) - Historical block queries and WebSocket subscriptions for backfilling and batch processing

**HyperEVM APIs:**

- **Ethereum JSON-RPC API** \- Full compatibility with Ethereum tooling (Foundry, Hardhat, Web3 libraries)
- **Debug API** \- Advanced transaction tracing and debugging capabilities
- **Trace API** \- Detailed transaction analysis and monitoring tools

Plan Requirement

Please note that to access Hyperliquid's JSON-RPC API, WebSocket (WSS), and gRPC streaming, you need a **Quicknode Build plan or higher**. [View pricing](https://www.quicknode.com/pricing) to upgrade.

**REST API:** If you are on a **free trial** plan, we provide a URL for you to use, but it is not specific to your Quicknode account. Please see [hyperliquidapi.com](https://hyperliquidapi.com/) for details and our [Discord](https://discord.gg/quicknode) for support.

For detailed method documentation and implementation guides, refer to the specific API sections below.

## Supported APIs [​](https://www.quicknode.com/docs/hyperliquid/api-overview\#supported-apis "Direct link to Supported APIs")

[HyperCore JSON-RPC API\\
\\
HTTP JSON-RPC methods for historical block data retrieval and WebSocket subscriptions including trades, fills, orders, and events](https://www.quicknode.com/docs/hyperliquid/json-rpc/hl_getBatchBlocks)

[HyperCore REST API\\
\\
HTTP REST endpoints for order lifecycle management (build and send with signatures), builder fee approvals, market discovery, order validation, and enriched order queries](https://www.quicknode.com/docs/hyperliquid/rest-api/build-order)

[HyperCore Info Endpoint\\
\\
Query exchange metadata, user account data, and market information using Hyperliquid's specialized Info API endpoints](https://www.quicknode.com/docs/hyperliquid/info-endpoints)

[HyperCore gRPC Streaming API\\
\\
Real-time streaming methods for trades, orders, book updates, and blockchain events using high-performance gRPC bidirectional streaming](https://www.quicknode.com/docs/hyperliquid/grpc-api)

[Ethereum JSON-RPC API\\
\\
Core Ethereum protocol methods for blockchain interaction, account management, and transaction processing](https://www.quicknode.com/docs/hyperliquid/eth_accounts)

[Hyperliquid Trace API\\
\\
Transaction tracing tools for debugging smart contracts and analyzing internal transaction flows](https://www.quicknode.com/docs/hyperliquid/trace_block)

[Hyperliquid Debug API\\
\\
Development and debugging utilities for deep blockchain analysis and transaction inspection](https://www.quicknode.com/docs/hyperliquid/debug_getBadBlocks)

## Supported Networks [​](https://www.quicknode.com/docs/hyperliquid/api-overview\#supported-networks "Direct link to Supported Networks")

Quicknode provides access to the following Hyperliquid networks:

Mainnet

**Type:** Production

**Chain ID:**
999

**HTTP:**

**WSS:**

**Archive:** Partial

**Pruning:** See comment below\*

Testnet

**Type:** Testnet

**Chain ID:**
998

**HTTP:**

**WSS:**

**Archive:** No

**Pruning:** pruned to last 250 blocks

Network

Type

Chain ID

HTTP

WSS

Archive

Pruning

Mainnet

Production

999

Partial

See comment below\*

Testnet

Testnet

998

No

pruned to last 250 blocks

**\*Pruning Policy:**

`/evm` → Partial historical data; availability varies based on Hyperliquid's peering model

`/nanoreth` → Extended historical archive with tracing support

Learn more about Hyperliquid endpoints [here](https://www.quicknode.com/docs/hyperliquid/endpoints)

## Supported Products [​](https://www.quicknode.com/docs/hyperliquid/api-overview\#supported-products "Direct link to Supported Products")

The following Quicknode products are supported on the Hyperliquid blockchain:

[Streams\\
\\
Real-time and historical blockchain data ingestion with exactly-once delivery guarantees and custom filtering.](https://www.quicknode.com/docs/streams/getting-started)

[Webhooks\\
\\
HTTP endpoint notifications for blockchain events with payload customization and retry mechanisms.](https://www.quicknode.com/docs/webhooks/getting-started)

Last updated on **Feb 27, 2026**

###### Share this doc

[Previous\\
\\
Error Codes](https://www.quicknode.com/docs/hyperliquid/error-references) [Next\\
\\
Overview](https://www.quicknode.com/docs/hyperliquid/datasets)

- [Supported APIs](https://www.quicknode.com/docs/hyperliquid/api-overview#supported-apis)
- [Supported Networks](https://www.quicknode.com/docs/hyperliquid/api-overview#supported-networks)
- [Supported Products](https://www.quicknode.com/docs/hyperliquid/api-overview#supported-products)

Ask AI