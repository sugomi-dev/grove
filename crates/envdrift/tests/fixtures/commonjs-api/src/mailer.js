const nodemailer = require('nodemailer');

const env = process.env;

module.exports = nodemailer.createTransport({
  host: env.SMTP_HOST,
  auth: { user: env.SMTP_USER, pass: env['SMTP_PASS'] },
});
