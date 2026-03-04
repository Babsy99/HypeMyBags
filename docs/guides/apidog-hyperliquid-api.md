- Products
- Learn
- [Download](https://apidog.com/download)
- [Pricing](https://apidog.com/pricing)
- [API Hub](https://apidog.com/apihub)
- [Apidog Europe](https://apidog.com/help/eu)

- [Launch App](https://app.apidog.com/user/login)


[Viewpoint](https://apidog.com/blog/viewpoint/) [Tutorials](https://apidog.com/blog/tutorials/) [Effective Strategies](https://apidog.com/blog/effective-strategies/) [Product Updates](https://apidog.com/blog/product-updates/) [Software Reviews](https://apidog.com/blog/software-reviews/) [All](https://apidog.com/blog/all/)

[Blog](https://apidog.com/blog/) [Tutorials](https://apidog.com/blog/tutorials/)

# How to Use Hyperliquid API

Master the Hyperliquid API for efficient decentralized trading. This comprehensive technical guide explains authentication, endpoints, order placement, and real-time data handling with the hyperliquid api.

![Ashley Innocent](https://assets.apidog.com/blog-next/2024/12/1.jpg)

Ashley Innocent

28 January 2026

![How to Use Hyperliquid API](https://assets.apidog.com/blog-next/2026/01/hyperliquid-api.png)

The Hyperliquid platform stands out as a high-performance decentralized exchange for perpetual futures, offering low-latency trading and advanced features for developers. Developers frequently turn to the hyperliquid api to automate trades, monitor markets, and build custom applications.

💡

This guide walks you through the process step by step, from setup to advanced usage. To streamline your development workflow, download Apidog for free—it serves as an excellent API client for testing hyperliquid api endpoints, allowing you to send requests, inspect responses, and debug issues without writing extra code.

How to Generate A Public API Documentation \[Under 5 Minutes Guide\] - YouTube

[Photo image of Apidog](https://www.youtube.com/channel/UC8TB6OOsycA1jMFmRFGE64Q?embeds_referring_euri=https%3A%2F%2Fapidog.com%2F)

Apidog

917 subscribers

[How to Generate A Public API Documentation \[Under 5 Minutes Guide\]](https://www.youtube.com/watch?v=UMl4Vo_RwkU)

Apidog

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

[Watch on](https://www.youtube.com/watch?v=UMl4Vo_RwkU&embeds_referring_euri=https%3A%2F%2Fapidog.com%2F)

0:00

0:00 / 6:19

•Live

•

# Apidog: A Real Design-first API Development Platform

[Sign Up for Free](https://app.apidog.com/) [Download Now](https://assets.apidog.com/download/Apidog-linux-latest.zip)

![app](https://assets.apidog.com/static/www/assets/images/app.png)

button

You start by understanding the core components of the hyperliquid api. The API divides into key categories: the Info API for querying market data, the Exchange API for trading actions, and WebSocket for real-time updates. Furthermore, SDKs in languages like Python and Node.js simplify interactions. As you proceed, you will see how small adjustments in request parameters lead to significant improvements in execution efficiency.

## What Is the Hyperliquid API?

[The hyperliquid api](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api) enables programmatic access to Hyperliquid's decentralized perpetuals exchange. It supports operations on both mainnet and testnet environments. You connect to [mainnet](https://api.hyperliquid.xyz/) and [testnet z](https://api.hyperliquid-testnet.xyz/). The API uses JSON for requests and responses, relying on HTTP POST for most actions and WebSocket for subscriptions.

![](https://assets.apidog.com/blog-next/2025/10/image-93.png)

You authenticate using private keys rather than traditional API keys in some cases, but Hyperliquid also offers API wallets for secure delegation. These wallets act on behalf of your main account without withdrawal permissions, enhancing security for automated trading. For instance, you generate an API wallet through the Hyperliquid app, authorize it, and use its private key in your scripts.

Next, consider the data types. The API employs specific structs and enums. Assets are identified by indices from the universe list, order sides use booleans (true for buy, false for sell), and time-in-force options include 'Gtc' for good 'til canceled. You retrieve these details from metadata endpoints to ensure accuracy in your requests.

With this foundation, you move to setting up your development environment. Proper configuration prevents common errors and speeds up iteration.

## Setting Up Your Environment for Hyperliquid API

You begin setup by choosing your programming language and installing the relevant SDK. For Python users, the hyperliquid-python-sdk provides a robust starting point. Install it via pip with the command `pip install hyperliquid-python-sdk`. [This SDK](https://github.com/hyperliquid-dex/hyperliquid-python-sdk) handles connections, authentication, and common operations.

![](https://assets.apidog.com/blog-next/2025/10/image-94.png)

You then configure your credentials. Create a config.json file with your account address (public key) and secret key (private key). For security, you generate a dedicated API wallet. Navigate to the Hyperliquid app, select "More > API," enter a name for the key, paste your wallet address, and click "Generate." Authorize the API wallet, and copy its private key into your config.

The SDK imports constants for URLs, such as `constants.TESTNET_API_URL` for testing. You initialize clients like this:

```python
from hyperliquid.info import Info
from hyperliquid.utils import constants

info = Info(constants.TESTNET_API_URL, skip_ws=True)
```

This setup skips WebSocket initially, focusing on HTTP. You test the connection by querying user state:

```python
user_state = info.user_state("your_account_address")
print(user_state)
```

If the response shows your account details, your environment works correctly. However, if you encounter errors, check your private key and network selection.

For Node.js, you use the @nktkas/hyperliquid package. Install it with npm, then set up transports and clients using ethers for wallet management. You specify `isTestnet: true` to avoid real funds during development.

Tools like Apidog complement this setup. You import the hyperliquid api specs into Apidog, authenticate with your keys, and simulate requests. This approach reveals response structures quickly, saving time on manual coding.

![](https://assets.apidog.com/blog-next/2025/10/apidog-animate-post-3.png)

Once configured, you advance to authentication methods. Proper authentication ensures your actions execute securely.

## Authenticating with Hyperliquid API

You authenticate primarily through private key signing, as Hyperliquid operates on a blockchain-based system. The SDKs handle signing automatically when you provide a wallet instance.

For direct API calls without SDKs, you sign payloads using your private key. The request body includes a nonce for replay protection, and you post to /exchange or /info endpoints.

API wallets add flexibility. You create one by naming it, linking it to your main wallet address, generating the key, and authorizing it. This wallet performs trades but cannot withdraw funds, reducing risk for bots. In code, you use the API wallet's private key while specifying the main account address.

You test authentication by sending a simple info request. If unauthorized, the API returns an error like "User or API Wallet does not exist." To fix this, ensure your wallet holds minimum collateral, such as USDC for perpetuals.

Security remains paramount. You store keys in environment variables or secure vaults, rotate them periodically, and monitor for unusual activity. With authentication in place, you explore the Info API endpoints.

## Exploring Info API Endpoints

The Info API provides read-only access to market and account data. You use it to fetch metadata, prices, orders, and more, without authentication for public data.

You start with the meta endpoint, which returns asset universe and contexts. In Node.js:

```javascript
const [meta] = await infoClient.metaAndAssetCtxs();
```

This yields an array of assets with names, indices, and specs like max leverage. You use the asset index in trading requests.

Next, you query mid prices with allMids, which returns current midpoints for all pairs. Open orders come from openOrders, requiring your address.

Other endpoints include:

- userState: Retrieves positions, margins, and balances.
- fundingHistory: Shows funding rates over time.
- l2Book: Provides level 2 order book for a coin.

You send POST requests with JSON bodies like {"type": "meta"} to /info. Responses use consistent structures, with "data" containing the results.

[Apidog](https://apidog.com/) helps here—you set up a collection for Info API, add requests for each type, and parameterize coins or addresses. This visualization aids in understanding data flow.

![](https://assets.apidog.com/blog-next/2025/10/main-interface-6.png)

As you gather data, you transition to the Exchange API for executing trades.

## Using Exchange API Endpoints for Trading

The Exchange API handles actions like ordering, canceling, and modifying. You authenticate all requests with signed payloads.

You place orders by defining parameters: asset index, side, price, size, reduce-only flag, and type (limit or market). For a limit sell:

In Elixir (from SDK docs):

```elixir
Hyperliquid.Api.Exchange.place_order(order)
```

Where order is a map with a: asset, b: false (sell), p: "100", s: "0.1", r: false, t: {limit: {tif: "Gtc"}}.

The response includes status and order ID if successful.

You cancel orders using asset and oid (order ID):

```elixir
Hyperliquid.Api.Exchange.cancel_order(asset, oid)
```

For batches, you use cancel\_orders with a list.

Modifications follow similarly: specify oid and new params.

Other actions include updating leverage:

```elixir
Hyperliquid.Api.Exchange.update_leverage(asset, is_cross, leverage)
```

And transfers, like spot\_perp\_transfer for moving funds between accounts.

You handle errors by checking response status— "ok" for success, else details like insufficient margin.

Examples demonstrate practical use. For instance, you build a bot that places a buy order when price drops below a threshold, using info for price checks and exchange for placement.

Furthermore, you integrate WebSocket for real-time updates to enhance responsiveness.

## Integrating WebSocket for Real-Time Data

You connect to WebSocket for live streams. Use wss://api.hyperliquid.xyz/ws for mainnet or testnet equivalent.

You subscribe by sending JSON: {"method": "subscribe", "subscription": {"type": "trades", "coin": "SOL"}}.

The server responds with confirmation, then pushes updates like new trades.

You handle topics such as orderbook, user events, and notifications. In Python SDK, set skip\_ws=False to enable.

This real-time capability allows you to react instantly to market changes, such as adjusting orders on fills.

With endpoints covered, you examine the Python SDK in depth.

## Leveraging the Hyperliquid Python SDK

The Python SDK abstracts API calls into classes. You import Info for queries and Exchange for actions.

You place a basic order like this (from examples):

First, load config:

```python
import json

def address_and_private_key():
    with open("examples/config.json") as f:
        config = json.load(f)
    return config["account_address"], config["secret_key"]
```

Then, initialize Exchange:

```python
from hyperliquid.exchange import Exchange
from hyperliquid.utils import constants

address, private = address_and_private_key()
exchange = Exchange(address, private, base_url=constants.TESTNET_API_URL)
```

Place order:

```python
order_result = exchange.order("BTC", True, 0.02, 30000, {"limit": {"tif": "Gtc"}})
print(order_result)
```

This buys 0.02 BTC at $30,000 limit.

You extend this for advanced features, like batch orders or cancellations.

The SDK also supports vault addresses for managed accounts.

Examples in the repo cover basic\_order, user\_state, and more, demonstrating full workflows.

As you build, you incorporate best practices to optimize performance.

## Best Practices for Hyperliquid API Usage

You monitor rate limits to avoid throttling—Hyperliquid enforces per-IP and per-account limits.

You use testnet for all development to prevent financial loss.

Error handling involves logging details and retrying transient failures with backoff.

For scalability, you batch requests where possible, like multiple cancels.

Security extends to using API wallets and least-privilege principles.

You also version your code with SDK updates, as Hyperliquid follows semantic versioning.

Tools like [Apidog assist in mocking](https://apidog.com/api-mocking) responses for unit tests.

![](https://assets.apidog.com/blog-next/2025/10/image-96.png)

Troubleshooting comes next when issues arise.

## Troubleshooting Common Hyperliquid API Issues

You encounter "Insufficient margin" when collateral is low—deposit USDC to resolve.

If "Asset not found," verify indices from meta.

Authentication errors stem from invalid keys—regenerate and authorize API wallets.

Network issues require checking URLs and using proxies if needed.

You debug with Apidog by replaying failed requests.

Logs from SDKs provide timestamps and payloads for analysis.

With these tips, you maintain reliable integrations.

## Advanced Use Cases with Hyperliquid API

You build trading bots that monitor l2Book and place orders on imbalances.

Strategies involve funding rates from history to arb opportunities.

Sub-accounts enable segregated trading: create with name, transfer funds, and trade separately.

Vault transfers support shared liquidity pools.

You simulate with historical data from API to backtest.

Integration with Apidog allows collaborative debugging in teams.

Finally, you wrap up by considering future enhancements.

## Conclusion: Mastering Hyperliquid API for Decentralized Trading

You now possess the knowledge to effectively use the hyperliquid api. From setup and authentication to endpoints and SDKs, this guide equips you for building sophisticated applications. Remember, incremental refinements in your code yield substantial performance gains. Experiment on testnet, leverage tools like Apidog, and stay updated with Hyperliquid's docs. As the platform evolves, your skills position you to capitalize on new features.

# Apidog: A Real Design-first API Development Platform

[Sign Up for Free](https://app.apidog.com/) [Download Now](https://assets.apidog.com/download/Apidog-linux-latest.zip)

![app](https://assets.apidog.com/static/www/assets/images/app.png)

button

How to Generate A Public API Documentation \[Under 5 Minutes Guide\] - YouTube

[Photo image of Apidog](https://www.youtube.com/channel/UC8TB6OOsycA1jMFmRFGE64Q?embeds_referring_euri=https%3A%2F%2Fapidog.com%2F)

Apidog

917 subscribers

[How to Generate A Public API Documentation \[Under 5 Minutes Guide\]](https://www.youtube.com/watch?v=UMl4Vo_RwkU)

Apidog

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

[Watch on](https://www.youtube.com/watch?v=UMl4Vo_RwkU&embeds_referring_euri=https%3A%2F%2Fapidog.com%2F)

0:00

0:00 / 6:19

•Live

•

In this article

[What Is the Hyperliquid API?](https://apidog.com/blog/hyperliquid-api/#what-is-the-hyperliquid-api) [Setting Up Your Environment for Hyperliquid API](https://apidog.com/blog/hyperliquid-api/#setting-up-your-environment-for-hyperliquid-api) [Authenticating with Hyperliquid API](https://apidog.com/blog/hyperliquid-api/#authenticating-with-hyperliquid-api) [Exploring Info API Endpoints](https://apidog.com/blog/hyperliquid-api/#exploring-info-api-endpoints) [Using Exchange API Endpoints for Trading](https://apidog.com/blog/hyperliquid-api/#using-exchange-api-endpoints-for-trading) [Integrating WebSocket for Real-Time Data](https://apidog.com/blog/hyperliquid-api/#integrating-websocket-for-real-time-data) [Leveraging the Hyperliquid Python SDK](https://apidog.com/blog/hyperliquid-api/#leveraging-the-hyperliquid-python-sdk) [Best Practices for Hyperliquid API Usage](https://apidog.com/blog/hyperliquid-api/#best-practices-for-hyperliquid-api-usage) [Troubleshooting Common Hyperliquid API Issues](https://apidog.com/blog/hyperliquid-api/#troubleshooting-common-hyperliquid-api-issues) [Advanced Use Cases with Hyperliquid API](https://apidog.com/blog/hyperliquid-api/#advanced-use-cases-with-hyperliquid-api) [Conclusion: Mastering Hyperliquid API for Decentralized Trading](https://apidog.com/blog/hyperliquid-api/#conclusion-mastering-hyperliquid-api-for-decentralized-trading)

Apidog: A Real Design-first API Development Platform

API Design

API Documentation

API Debugging

Automated Testing

API Mocking

More

[Get started for free](https://app.apidog.com/) [Request demo](https://zcal.co/apidog/demo/)

Explore more

[![Postman Is Too Expensive? Try These 5 Free Tools](https://assets.apidog.com/blog-next/2026/03/Postman-alternative.jpeg)](https://apidog.com/blog/best-free-postman-replacement/)

[Postman Is Too Expensive? Try These 5 Free Tools](https://apidog.com/blog/best-free-postman-replacement/)

Postman got expensive. These 5 free API tools give you unlimited users, mock servers, and team collaboration, no credit card required.",

3 March 2026

[![Postman Pricing 2026: What They Changed & Why You Should Switch](https://assets.apidog.com/blog-next/2026/03/Postman-Pricing-2026.jpeg)](https://apidog.com/blog/postman-pricing-2026/)

[Postman Pricing 2026: What They Changed & Why You Should Switch](https://apidog.com/blog/postman-pricing-2026/)

Postman's 2026 pricing just changed, Free plan is now solo-only and Teams cost $19/user. Here's what changed and the free alternative worth switching to.

3 March 2026

[![How to Use Qwen 3.5 with Ollama](https://assets.apidog.com/blog-next/2026/03/ollama-qwen.jpeg)](https://apidog.com/blog/use-qwen-3-5-with-ollama/)

[How to Use Qwen 3.5 with Ollama](https://apidog.com/blog/use-qwen-3-5-with-ollama/)

Learn how to run Qwen 3.5 small models (0.8B, 2B, 4B, 9B) locally using Ollama. Step-by-step installation, commands, API setup, and performance comparison.

3 March 2026

Practice API Design-first in Apidog

Discover an easier way to build and use APIs

[Sign up for free](https://app.apidog.com/user/login)Download

All-in-One API Platform: Design, Debug, Mock, Test, and Document

English

PRODUCTS

[Download Apidog](https://apidog.com/download/) [Pricing](https://apidog.com/pricing/) [Apidog Europe](https://apidog.com/help/eu) [API](https://openapi.apidog.io/) [Changelog](https://apidog.canny.io/changelog/) [Wall of love](https://testimonial.to/apidog/all)

RESOURCES

[Help Docs](https://docs.apidog.com/) [Getting Started](https://docs.apidog.com/overview-644404m0) [Video Tutorials](https://www.youtube.com/@Apidoghq) [Blog](https://apidog.com/blog/) [Newsletter](https://apidog.com/blog/product-updates/) [Articles](https://apidog.com/articles/) [Roadmap](https://github.com/orgs/apidog/projects/4)

SUPPORT

[About us](https://apidog.com/about/) [Request a Demo](https://zcal.co/apidog/demo) [Migration](https://docs.apidog.com/overview-633036m0) [Contact us](mailto:support@apidog.com) [Term of use](https://legal.apidog.io/) [Security and compliance](https://trust.apidog.com/) [Service status](https://status.apidog.com/)

COMPARE

[vs Postman](https://apidog.com/compare/apidog-vs-postman/) [vs Insomnia](https://apidog.com/compare/apidog-vs-insomnia/) [vs Hoppscotch](https://apidog.com/compare/apidog-vs-hoppscotch/) [vs RapidAPI](https://apidog.com/compare/apidog-vs-rapidapi/) [vs Stoplight](https://apidog.com/compare/apidog-vs-stoplight/) [vs Readme](https://apidog.com/compare/apidog-vs-readme/)

![logo](https://assets.apidog.com/static/www/assets/images/20241217/footer-logo.png)

©2026 Apidog, Inc.