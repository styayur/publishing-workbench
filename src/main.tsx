import './style.css';
import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { desktop } from './api';
ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);

if (import.meta.env.PROD && !desktop && 'serviceWorker' in navigator) {
  window.addEventListener(
    'load',
    () =>
      void navigator.serviceWorker.register('./sw.js').catch(() => {
        const notice = document.createElement('p');
        notice.setAttribute('role', 'alert');
        notice.textContent = '离线外壳安装失败，请检查存储权限并备份草稿。';
        document.body.prepend(notice);
      }),
  );
}
