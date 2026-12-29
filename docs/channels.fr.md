# Discuter avec Homy depuis Telegram ou WhatsApp

*English version: [channels.md](channels.md).*

Chaque membre du foyer peut avoir un chat privé avec Homy dans Telegram ou WhatsApp. On lui écrit
comme dans la barre « Demander » de l'app :

- « Qu'est-ce qu'on doit encore payer ce mois-ci ? »
- « Ajoute du lait, des œufs et 2 kg de pommes à la liste de courses. »
- « Mets le dentiste de Tom le 12 janvier à 14h30. »
- Une **photo ou un PDF** de facture ou de courrier arrive dans votre boîte de réception. Homy le
  lit et répond avec ce qu'il a trouvé, par exemple « Facture : Swisscom, CHF 84.50, échéance
  31.12.2026 ». Le document y attend que vous l'acceptiez, sauf si vous laissez Homy accepter ce dont il est
  sûr (**Boîte de réception → Options → Accepter automatiquement**).

**Votre chat est privé.** Le foyer partage un seul bot Telegram et un seul numéro WhatsApp, mais
chaque membre relie son propre chat. Les autres membres ne peuvent pas le lire, et l'assistant y
agit en votre nom : il voit vos propres affaires et ce qui est partagé avec vous (Famille et les
espaces dont vous faites partie), rien d'autre. Les factures privées de votre conjoint ou une
liste de cadeaux qu'on vous cache restent invisibles, dans le chat comme dans l'app.

Il y a deux étapes :

1. **Une fois par foyer**, le propriétaire ou un admin connecte Telegram, WhatsApp ou les deux :
   [Telegram](#connecter-telegram-5-minutes), [WhatsApp](#connecter-whatsapp-10-minutes).
2. **Chaque membre** relie son propre chat en une minute : [reliez votre chat](#reliez-votre-chat).

Homy affiche les mêmes étapes à l'écran : vous pouvez aussi les suivre directement là.

---

## Connecter Telegram (5 minutes)

Telegram est le plus simple. Il fonctionne depuis n'importe quel serveur à la maison, sans
adresse publique.

Il vous faut Telegram sur votre téléphone ou votre ordinateur, et un compte admin dans Homy.

1. **Créez un bot.** Dans Homy, ouvrez **Réglages du foyer → Canaux**. Sous Telegram, touchez
   **Ouvrir @BotFather**. (Vous pouvez aussi chercher `@BotFather` dans Telegram ; il a une coche
   bleue.) Touchez **Démarrer**, puis envoyez `/newbot`.
2. **Nommez-le.** BotFather demande deux choses :
   - un nom visible, par exemple `Homy Dupont` ;
   - un nom d'utilisateur qui finit par `bot`, par exemple `homy_dupont_bot`. S'il est pris,
     essayez-en un autre.
3. **Collez le jeton.** BotFather répond avec un long jeton comme `123456789:AAHk3…`. Copiez-le en
   entier, collez-le dans Homy sous **Jeton du bot** et touchez **Connecter**. Homy le vérifie
   auprès de Telegram et affiche **Connecté en tant que @homy_dupont_bot**.
4. **Essayez.** Touchez **Relier mon Telegram** et suivez [reliez votre chat](#reliez-votre-chat).
   Envoyez ensuite « bonjour » au bot.

**Un problème ?**

| Vous voyez | Faites ceci |
| --- | --- |
| « this doesn't look like a bot token » | Copiez tout le jeton : les chiffres, les deux-points et les lettres, sans espace. |
| Le jeton est refusé | Il est mal copié ou révoqué. Envoyez `/token` à BotFather, choisissez votre bot et copiez le nouveau. |
| « Déjà connecté à un autre foyer » | Chaque foyer a besoin de son propre bot. Créez-en un autre avec `/newbot`. |
| Le bot ne répond pas | Attendez 10 secondes après la connexion, puis réessayez. Vérifiez que le serveur Homy est allumé. |

## Connecter WhatsApp (10 minutes)

Il y a deux façons. Homy propose celle que votre serveur permet.

### Avec un téléphone de secours (facile)

Homy se relie à un numéro WhatsApp comme le fait WhatsApp Web. Les membres écrivent ensuite à ce
numéro.

> **Utilisez un numéro de secours, jamais le vôtre.** Cette connexion n'est pas officielle :
> WhatsApp peut bloquer un numéro qu'il soupçonne d'automatisation. Une carte prépayée dans un
> ancien téléphone suffit. Pour une solution officielle, voyez l'API Business plus bas.

Il vous faut :
- un téléphone avec WhatsApp (ou WhatsApp Business) sur le numéro de secours. Il doit rester
  allumé et se connecter à internet de temps en temps ; il n'a pas besoin d'être avec vous ;
- un compte admin dans Homy ;
- le pont WhatsApp sur votre serveur. Si Homy indique qu'il « demande le pont WhatsApp »,
  demandez à la personne qui gère votre serveur ([guide d'auto-hébergement → WhatsApp](self-hosting.md#whatsapp)).

Étapes :
1. **Trouvez un numéro de secours.** Mettez la carte SIM dans le téléphone de secours, installez
   WhatsApp et configurez-le avec ce numéro. Donnez-lui un nom et une photo reconnaissables, par
   exemple « Homy ».
2. **Reliez-le à Homy.** Dans Homy, ouvrez **Réglages du foyer → Canaux → WhatsApp → Avec un
   téléphone de secours**, et touchez **Afficher le code QR**. Sur le téléphone de secours,
   ouvrez WhatsApp → **Réglages** (iPhone) ou **⋮** (Android) → **Appareils connectés** →
   **Connecter un appareil**, et scannez le code à l'écran. Homy affiche **Connecté · +41 …**
   quelques secondes plus tard.
   - Impossible de scanner ? Touchez **Relier avec un numéro de téléphone**, tapez le numéro de
     secours avec l'indicatif du pays, puis **Obtenir un code**. Sur le téléphone, choisissez
     **Connecter avec un numéro de téléphone** et tapez le code de 8 caractères.
3. **Essayez.** Touchez **Relier mon WhatsApp** et suivez [reliez votre chat](#reliez-votre-chat).

**Un problème ?**

| Vous voyez | Faites ceci |
| --- | --- |
| Le code QR ne se scanne pas | Il change toutes les 20 secondes : scannez le plus récent. Agrandissez la fenêtre ou zoomez. |
| Rien ne se passe après le scan | Gardez le téléphone en ligne, WhatsApp ouvert, pendant une minute. |
| « Impossible de connecter de nouveaux appareils pour le moment » | Mettez WhatsApp à jour. Un numéro configuré très récemment doit parfois attendre quelques heures. |
| « Le téléphone de secours n'est pas connecté » dans Homy | Allumez le téléphone et connectez-le à internet. S'il a été déconnecté dans WhatsApp, touchez **Déconnecter** dans Homy et reliez-le à nouveau. |

### Avec l'API WhatsApp Business (officielle)

L'API officielle de Meta. Elle demande plus de préparation : un compte développeur Meta, et Homy
accessible depuis internet en **HTTPS** (un reverse proxy comme Caddy, ou un tunnel comme
Cloudflare Tunnel ou Tailscale Funnel).

1. Dans le tableau de bord développeur de Meta, créez une app avec le produit WhatsApp et ajoutez
   un numéro (le numéro de test de Meta suffit pour essayer). Notez :
   - l'**identifiant du numéro** (WhatsApp → Configuration de l'API) ;
   - un **jeton d'accès** permanent, d'un utilisateur système avec `whatsapp_business_messaging` ;
   - la **clé secrète de l'app** (Paramètres de l'app → Général).
2. Dans Homy, ouvrez **Réglages du foyer → Canaux → WhatsApp → API Business**, entrez les trois
   valeurs et touchez **Connecter**. Homy affiche une **URL de rappel** et un **jeton de
   vérification**.
3. Chez Meta, ouvrez WhatsApp → Configuration, entrez cette URL et ce jeton, et abonnez-vous au
   champ **messages**.
4. Reliez votre propre chat pour essayer.

Homy vérifie chaque message envoyé par Meta avec la clé secrète de l'app.

---

## Reliez votre chat

Chaque membre le fait une fois, depuis son propre compte Homy.

1. Dans Homy, ouvrez **Réglages → Messagerie** et touchez **Relier mon Telegram** ou **Relier mon
   WhatsApp**. Un code à 6 chiffres apparaît. Il fonctionne une fois, pendant 15 minutes.
2. Ouvrez le chat avec le code déjà tapé :
   - **sur votre téléphone**, touchez **Ouvrir dans Telegram** ou **Ouvrir dans WhatsApp** ;
   - **sur un ordinateur**, scannez le code QR à côté du code avec l'appareil photo du téléphone.
3. Envoyez le message (`/start 123456` dans Telegram, `link 123456` dans WhatsApp). Vous pouvez
   aussi le taper vous-même au bot ou au numéro du foyer.
4. Homy répond « C'est fait : ce chat est relié à Homy », et l'app affiche votre chat. Essayez
   « Qu'est-ce qui est à payer cette semaine ? » ou envoyez la photo d'une facture.

Si Homy indique que le chat est désactivé pour vous, le propriétaire du foyer peut l'activer dans
**Réglages du foyer → Membres**. Touchez **Délier** dans Réglages → Messagerie pour délier un
chat, par exemple sur un téléphone perdu.

### Ce que vous pouvez envoyer

- N'importe quelle question ou demande, en français ou en anglais.
- `/new` (ou `/nouveau`) commence une nouvelle conversation.
- Des photos et des PDF (jusqu'à 20 Mo sur Telegram) : ils arrivent dans votre boîte de
  réception. Ajoutez une légende pour laisser une note. Sur Telegram, plusieurs photos d'un
  courrier envoyées ensemble peuvent devenir un seul PDF scanné.
- Quand l'assistant prépare un e-mail pour vous, répondez `oui` pour l'envoyer ou `non` pour
  annuler.

Seuls les chats privés reçoivent une réponse ; les groupes sont ignorés.

### Inviter quelqu'un et le faire discuter

Quand un admin crée une invitation (**Réglages du foyer → Membres → Inviter quelqu'un**), Homy
affiche un message à envoyer avec : où s'inscrire, le code, et comment relier son chat ensuite.

---

## Vie privée et sécurité

- Chaque chat agit uniquement au nom de son membre. Les autres membres, y compris les admins, ne
  peuvent pas lire votre chat. L'assistant ne voit pas les affaires privées des autres.
- Un chat relié peut faire ce que vous faites dans l'app, sauf supprimer. Déliez un téléphone
  perdu dans Réglages → Messagerie. Déconnecter le bot ou le numéro arrête tous les chats du
  foyer.
- Les jetons de bot, les clés WhatsApp et la liaison du téléphone de secours restent sur votre
  serveur Homy et ne sont jamais affichés dans l'app.
- Les messages passent par les serveurs de Telegram ou de WhatsApp, puis par le fournisseur d'IA
  choisi dans Réglages → IA. Choisissez Ollama si tout doit rester à la maison.

## Autres agents

Homy expose aussi ses outils en MCP (`/mcp`). `integrations/openclaw` contient une compétence
pour qui utilise déjà un agent OpenClaw : donnez à chaque personne son propre jeton, et son agent
ne voit que ses espaces. C'est facultatif ; les canaux ci-dessus n'ont besoin de rien d'autre.

## Pour les administrateurs du serveur

- `HOMY_WA_BRIDGE_URL` et `HOMY_WA_BRIDGE_SECRET` activent l'option du téléphone de secours :
  voir [auto-hébergement → WhatsApp](self-hosting.md#whatsapp) et
  [`integrations/whatsapp-bridge`](../integrations/whatsapp-bridge/README.md).
- `HOMY_TELEGRAM_API` (par défaut `https://api.telegram.org`) pointe vers un autre serveur Bot
  API, par exemple un serveur `telegram-bot-api` local, qui accepte des fichiers de plus de 20 Mo.
- `HOMY_WHATSAPP_API` (par défaut `https://graph.facebook.com/v21.0`) fixe la version de l'API
  Graph.
