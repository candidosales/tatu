# Frontend

## Batteries included

- [TypeScript](https://www.typescriptlang.org/): A typed superset of JavaScript
- [Vite+](https://viteplus.dev/): Build, format, lint and type check
- [React](https://reactjs.org/): A JavaScript library for building user interfaces
- [TanStack Start](https://tanstack.com/start/latest) in SPA mode: file routes in `src/routes/`; the build prerenders one `index.html` shell
- [TanStack Query](https://tanstack.com/query/latest): Data fetching and caching

# Development

To get started with the development of the frontend, follow these steps:

### 1. Install Packages

Use the following command to install the required packages using pnpm:

```sh
pnpm install
```

### 2. Run in Development Mode

Once the packages are installed, run your frontend application in development mode with the following command:

```sh
pnpm dev
```

This will start the development frontend server serving via Vite.

### 3. Build The application

To build your application run the following command:

```sh
pnpm build
```

After the build the `dist` folder is ready to be served by loco. Run `cargo loco start` and the frontend application will be served via Loco.
