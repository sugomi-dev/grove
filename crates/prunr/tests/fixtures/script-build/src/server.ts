import express from 'express';
import { routes } from './app.js';

express().use(routes).listen(3000);
